//! Code mode: an agent's JavaScript async arrow function, run in a QuickJS sandbox, where every
//! MCP tool is a function of the global object `statscraft`. The sandbox reaches nothing else:
//! no files, network, modules, timers, environment or processes. The script only orders tool
//! calls; data still change only through syntax.

use rquickjs::allocator::{Allocator, RustAllocator};
use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Function, Runtime, Value as Js};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A tool call from the script: the tool's result as JSON, or the message the script gets thrown.
pub type Call = fn(&str, Value) -> Result<Value, String>;

/// What a script may use. Each limit, when reached, ends the script with an error naming it.
#[derive(Clone, Copy)]
pub struct Limits {
    /// The script's own time; time inside tool calls does not count.
    pub time: Duration,
    pub heap: usize,
    pub stack: usize,
}

pub const LIMITS: Limits = Limits {
    time: Duration::from_secs(60),
    heap: 512 << 20,
    stack: 1 << 20,
};

/// The file name the script's own lines carry in error positions.
const FILE: &str = "code.js";

/// Builds `statscraft` from the tool names and `console.log` from the native hooks, then hides
/// the hooks.
const PRELUDE: &str = r#"(() => {
  const call = globalThis.__call, log = globalThis.__log;
  delete globalThis.__call;
  delete globalThis.__log;
  const statscraft = {};
  for (const name of JSON.parse(globalThis.__tools)) {
    statscraft[name] = (args) => {
      const text = JSON.stringify(args === undefined ? {} : args);
      if (text === undefined) throw new TypeError(`the arguments of ${name} must be an object`);
      return JSON.parse(call(name, text));
    };
  }
  delete globalThis.__tools;
  globalThis.statscraft = Object.freeze(statscraft);
  const text = (x) => typeof x === "string" ? x : JSON.stringify(x);
  globalThis.console = Object.freeze({ log: (...a) => log(a.map(text).join(" ")) });
})();"#;

/// Runs `code` and gives `{ok, value, logs, error}`: `value` is what the function returned, as
/// JSON; `error` has the message and, where QuickJS knows it, the line and column in `code`.
pub fn run(code: &str, tools: &[String], call: Call, limits: Limits) -> Value {
    let logs = Rc::new(RefCell::new(Vec::new()));
    let outcome = sandboxed(code, tools, call, limits, logs.clone());
    let logs = logs.take();
    match outcome {
        Ok(value) => json!({ "ok": true, "value": value, "logs": logs, "error": null }),
        Err(error) => json!({ "ok": false, "value": null, "logs": logs, "error": error }),
    }
}

fn sandboxed(
    code: &str,
    tools: &[String],
    call: Call,
    limits: Limits,
    logs: Rc<RefCell<Vec<String>>>,
) -> Result<Value, Value> {
    let failed = |message: String| json!({ "message": message });
    let reached = Reached::default();
    let heap = Capped {
        used: 0,
        limit: limits.heap,
        reached: reached.heap.clone(),
    };
    let runtime = Runtime::new_with_alloc(heap).map_err(|e| failed(e.to_string()))?;
    runtime.set_max_stack_size(limits.stack);
    let start = Instant::now();
    let in_tools = Rc::new(Cell::new(Duration::ZERO));
    {
        let (in_tools, time) = (in_tools.clone(), reached.time.clone());
        runtime.set_interrupt_handler(Some(Box::new(move || {
            let over = start.elapsed().saturating_sub(in_tools.get()) > limits.time;
            time.set(time.get() || over);
            over
        })));
    }
    // Context::full has no std or os module: those exist only in QuickJS's own command line
    let context = Context::full(&runtime).map_err(|e| failed(e.to_string()))?;
    context.with(|ctx| {
        let script_error = |e| caught(e, &limits, &reached);
        install(&ctx, tools, call, in_tools.clone(), logs)
            .catch(&ctx)
            .map_err(|e| failed(format!("{e}")))?;
        let function: Js = ctx
            .eval_with_options(format!("({code}\n)"), options())
            .catch(&ctx)
            .map_err(script_error)?;
        let Some(function) = function.into_function() else {
            return Err(failed(
                "code must be an async arrow function, such as async () => { ... }".into(),
            ));
        };
        let result = function
            .call::<_, rquickjs::promise::MaybePromise>(())
            .and_then(|maybe| maybe.finish::<Js>())
            .catch(&ctx);
        let result = match result {
            Ok(result) => result,
            Err(CaughtError::Error(rquickjs::Error::WouldBlock)) => {
                return Err(failed(
                    "the script waits for a promise that nothing settles: only the script's own \
                     promises and the statscraft calls can be awaited"
                        .into(),
                ));
            }
            Err(e) => return Err(script_error(e)),
        };
        let text = ctx
            .json_stringify(result)
            .catch(&ctx)
            .map_err(script_error)?;
        match text {
            Some(text) => {
                serde_json::from_str(&text.to_string().map_err(|e| failed(e.to_string()))?)
                    .map_err(|e| failed(e.to_string()))
            }
            None => Ok(Value::Null),
        }
    })
}

fn options() -> rquickjs::context::EvalOptions {
    let mut options = rquickjs::context::EvalOptions::default();
    options.global = true;
    options.strict = false;
    options.filename = Some(FILE.into());
    options
}

/// The native hooks and the prelude that turns them into `statscraft` and `console`.
fn install<'js>(
    ctx: &Ctx<'js>,
    tools: &[String],
    call: Call,
    in_tools: Rc<Cell<Duration>>,
    logs: Rc<RefCell<Vec<String>>>,
) -> rquickjs::Result<()> {
    let globals = ctx.globals();
    let hook = move |ctx: Ctx<'js>, name: String, args: String| -> rquickjs::Result<String> {
        let args: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
        let start = Instant::now();
        let result = call(&name, args);
        in_tools.set(in_tools.get() + start.elapsed());
        match result {
            Ok(value) => Ok(value.to_string()),
            Err(message) => Err(rquickjs::Exception::throw_message(&ctx, &message)),
        }
    };
    globals.set("__call", Function::new(ctx.clone(), hook)?)?;
    let log = move |line: String| logs.borrow_mut().push(line);
    globals.set("__log", Function::new(ctx.clone(), log)?)?;
    globals.set("__tools", serde_json::to_string(tools).expect("plain data"))?;
    let mut options = options();
    options.filename = Some("prelude.js".into());
    ctx.eval_with_options::<(), _>(PRELUDE, options)
}

/// Which limits the script reached: the error then names the limit, whatever QuickJS threw (out
/// of memory it may not manage to make an Error at all).
#[derive(Default)]
struct Reached {
    time: Rc<Cell<bool>>,
    heap: Rc<Cell<bool>>,
}

/// QuickJS's memory, with the heap limit kept here instead of by QuickJS, so that reaching it
/// is known for certain.
struct Capped {
    used: usize,
    limit: usize,
    reached: Rc<Cell<bool>>,
}

impl Capped {
    fn fits(&mut self, more: usize) -> bool {
        let fits = self.used.saturating_add(more) <= self.limit;
        if !fits {
            self.reached.set(true);
        }
        fits
    }
}

// SAFETY: every block comes from RustAllocator and goes back to it; this only counts sizes.
// QuickJS never passes a null pointer to dealloc or realloc (rquickjs and js_realloc_rt
// handle null before).
unsafe impl Allocator for Capped {
    fn alloc(&mut self, size: usize) -> *mut u8 {
        if !self.fits(size) {
            return std::ptr::null_mut();
        }
        let block = RustAllocator.alloc(size);
        if !block.is_null() {
            self.used += unsafe { RustAllocator::usable_size(block) };
        }
        block
    }

    fn calloc(&mut self, count: usize, size: usize) -> *mut u8 {
        if !self.fits(count.saturating_mul(size)) {
            return std::ptr::null_mut();
        }
        let block = RustAllocator.calloc(count, size);
        if !block.is_null() {
            self.used += unsafe { RustAllocator::usable_size(block) };
        }
        block
    }

    unsafe fn dealloc(&mut self, block: *mut u8) {
        unsafe {
            self.used -= RustAllocator::usable_size(block);
            RustAllocator.dealloc(block);
        }
    }

    unsafe fn realloc(&mut self, block: *mut u8, size: usize) -> *mut u8 {
        let old = unsafe { RustAllocator::usable_size(block) };
        if size > old && !self.fits(size - old) {
            return std::ptr::null_mut();
        }
        let moved = unsafe { RustAllocator.realloc(block, size) };
        if !moved.is_null() {
            self.used = self.used - old + unsafe { RustAllocator::usable_size(moved) };
        }
        moved
    }

    unsafe fn usable_size(block: *mut u8) -> usize {
        unsafe { RustAllocator::usable_size(block) }
    }
}

/// The error of a script that threw or broke a limit, with its position in `code`.
fn caught(error: CaughtError<'_>, limits: &Limits, reached: &Reached) -> Value {
    let (message, stack) = match &error {
        CaughtError::Exception(e) => (
            e.message().unwrap_or_default(),
            e.stack().unwrap_or_default(),
        ),
        CaughtError::Value(v) => (
            v.ctx()
                .json_stringify(v.clone())
                .ok()
                .flatten()
                .and_then(|s| s.to_string().ok())
                .unwrap_or_else(|| "a value that is not an Error".into()),
            String::new(),
        ),
        CaughtError::Error(e) => (e.to_string(), String::new()),
    };
    let message = match message.as_str() {
        _ if reached.time.get() => format!(
            "the script ran longer than its limit of {} s of its own time (time inside tool \
             calls does not count)",
            limits.time.as_secs_f64()
        ),
        // QuickJS-ng's out of memory cannot be caught, so a refusal always ends the script here
        _ if reached.heap.get() => format!(
            "the script used more than its limit of {} MB of memory",
            limits.heap >> 20
        ),
        "out of memory" => format!(
            "the script used more than its limit of {} MB of memory",
            limits.heap >> 20
        ),
        // QuickJS-ng's words for a stack that is used up
        "stack overflow" | "Maximum call stack size exceeded" => format!(
            "the script nested calls deeper than its stack limit of {} MB allows",
            limits.stack >> 20
        ),
        _ => message,
    };
    let mut error = json!({ "message": message });
    if let Some((line, column)) = position(&stack) {
        error["line"] = line.into();
        // line 1 of the evaluated text starts with the "(" that wraps the code
        let column = if line == 1 {
            column.saturating_sub(1).max(1)
        } else {
            column
        };
        error["column"] = column.into();
    }
    error
}

/// The first `code.js:LINE:COLUMN` of a QuickJS stack: where in the script the error arose.
fn position(stack: &str) -> Option<(u64, u64)> {
    let at = stack.find(&format!("{FILE}:"))? + FILE.len() + 1;
    let mut numbers = stack[at..].split(':').map(|part| {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        digits.parse::<u64>().ok()
    });
    Some((numbers.next()??, numbers.next()??))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools() -> Vec<String> {
        vec!["echo".into(), "fails".into(), "slow".into()]
    }

    fn call(name: &str, args: Value) -> Result<Value, String> {
        match name {
            "echo" => Ok(args),
            "slow" => {
                std::thread::sleep(Duration::from_millis(400));
                Ok(json!("done"))
            }
            _ => Err(format!("{name} failed")),
        }
    }

    fn quick() -> Limits {
        Limits {
            time: Duration::from_millis(200),
            heap: 16 << 20,
            stack: 256 << 10,
        }
    }

    #[test]
    fn returns_the_value_and_the_logs() {
        let out = run(
            "async () => { console.log('a', 1, {b: 2}); const r = statscraft.echo({x: [1, 2]}); return r.x[1] + 1; }",
            &tools(),
            call,
            LIMITS,
        );
        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(out["value"], 3);
        assert_eq!(out["logs"], json!(["a 1 {\"b\":2}"]));
    }

    #[test]
    fn arguments_that_are_no_json_are_refused_by_name() {
        let out = run(
            "async () => statscraft.echo(() => 1)",
            &tools(),
            call,
            LIMITS,
        );
        assert_eq!(
            out["error"]["message"], "the arguments of echo must be an object",
            "{out}"
        );
    }

    #[test]
    fn a_tool_error_is_thrown_and_can_be_caught() {
        let out = run(
            "async () => { try { statscraft.fails({}); } catch (e) { return e.message; } }",
            &tools(),
            call,
            LIMITS,
        );
        assert_eq!(out["value"], "fails failed");
    }

    #[test]
    fn an_uncaught_error_gives_its_line_and_column() {
        let out = run(
            "async () => {\n  const a = 1;\n  throw new Error('no ' + a);\n}",
            &tools(),
            call,
            LIMITS,
        );
        assert_eq!(out["ok"], false);
        assert_eq!(out["error"]["message"], "no 1");
        assert_eq!(out["error"]["line"], 3, "{out}");
    }

    #[test]
    fn a_column_on_the_first_line_is_that_of_the_code() {
        let out = run(
            "async () => { throw new Error('x'); }",
            &tools(),
            call,
            LIMITS,
        );
        assert_eq!(out["error"]["line"], 1, "{out}");
        assert_eq!(out["error"]["column"], 25, "{out}");
    }

    #[test]
    fn a_syntax_error_gives_its_line() {
        let out = run("async () => {\n  let = ;\n}", &tools(), call, LIMITS);
        assert_eq!(out["ok"], false);
        assert_eq!(out["error"]["line"], 2, "{out}");
    }

    #[test]
    fn code_must_be_a_function() {
        let out = run("1 + 1", &tools(), call, LIMITS);
        assert_eq!(out["ok"], false);
        let message = out["error"]["message"].as_str().unwrap();
        assert!(message.contains("async arrow function"), "{message}");
    }

    #[test]
    fn nothing_outside_the_sandbox_is_there() {
        let out = run(
            "async () => [typeof require, typeof process, typeof fetch, typeof setTimeout, \
             typeof std, typeof os, typeof __call, typeof __log, typeof __tools, typeof statscraft.run_code]",
            &tools(),
            call,
            LIMITS,
        );
        assert_eq!(out["value"], json!(vec!["undefined"; 10]), "{out}");
        let out = run(
            "async () => { await import('os'); }",
            &tools(),
            call,
            LIMITS,
        );
        assert_eq!(out["ok"], false, "{out}");
    }

    #[test]
    fn an_endless_loop_stops_at_the_time_limit() {
        let out = run("async () => { while (true) {} }", &tools(), call, quick());
        assert_eq!(out["ok"], false);
        let message = out["error"]["message"].as_str().unwrap();
        assert!(
            message.contains("limit of 0.2 s of its own time"),
            "{message}"
        );
    }

    #[test]
    fn time_in_tool_calls_does_not_count() {
        let out = run("async () => statscraft.slow({})", &tools(), call, quick());
        assert_eq!(out["value"], "done", "{out}");
    }

    #[test]
    fn a_growing_array_stops_at_the_memory_limit() {
        let out = run(
            "async () => { const a = []; while (true) a.push('x'.repeat(1000) + a.length); }",
            &tools(),
            call,
            Limits {
                time: Duration::from_secs(60),
                ..quick()
            },
        );
        assert_eq!(out["ok"], false, "{out}");
        let message = out["error"]["message"].as_str().unwrap();
        assert!(message.contains("16 MB of memory"), "{message}");
    }

    #[test]
    fn the_script_cannot_catch_the_memory_limit() {
        let out = run(
            "async () => { const grow = () => { const a = []; while (true) a.push('x'.repeat(1000) + a.length); }; \
             try { grow(); } catch (e) { return 'caught'; } }",
            &tools(),
            call,
            Limits {
                time: Duration::from_secs(60),
                ..quick()
            },
        );
        assert_eq!(
            out["error"]["message"], "the script used more than its limit of 16 MB of memory",
            "{out}"
        );
    }

    #[test]
    fn deep_recursion_stops_at_the_stack_limit() {
        let out = run(
            "async () => { const f = (n) => f(n + 1) + 1; return f(0); }",
            &tools(),
            call,
            LIMITS,
        );
        assert_eq!(out["ok"], false);
        let message = out["error"]["message"].as_str().unwrap();
        assert!(message.contains("stack limit of 1 MB"), "{message}");
    }

    #[test]
    fn a_promise_nothing_settles_is_an_error() {
        let out = run(
            "async () => { await new Promise(() => {}); }",
            &tools(),
            call,
            LIMITS,
        );
        let message = out["error"]["message"].as_str().unwrap();
        assert!(message.contains("nothing settles"), "{message}");
    }

    #[test]
    fn undefined_comes_back_as_null() {
        let out = run("async () => {}", &tools(), call, LIMITS);
        assert_eq!(out["ok"], true);
        assert_eq!(out["value"], Value::Null);
    }
}
