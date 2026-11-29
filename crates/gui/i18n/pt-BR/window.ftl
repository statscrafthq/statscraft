# The parts every window shares: buttons of the dialogs, file dialogs, the status bar, the log,
# questions before closing, About.

button-ok = OK
button-paste = Colar
button-reset = Redefinir
button-cancel = Cancelar
button-close = Fechar
button-save = Salvar
button-dont-save = Não salvar
dialog-syntax = Sintaxe

filter-data-file = Arquivo de dados
filter-compressed-data-file = Arquivo de dados compactado
filter-excel-workbook = Pasta de trabalho do Excel
filter-web-page = Página da web
filter-pdf-document = Documento PDF
filter-png-image = Imagem PNG
filter-svg-image = Imagem SVG

window-data = Dados
window-untitled = Sem título
window-active = { $title } (ativo)
window-drop-files = Solte arquivos de dados, pastas de trabalho, texto, .sps ou .scout para abri-los
window-one-data-one-syntax = um arquivo de dados e um arquivo de sintaxe abertos por vez
window-opens = O Statscraft abre arquivos .sav, .zsav, .xlsx, .xlsm, .xls, .csv, .txt, .tab, .dat, .sps e .scout
window-not-opened = não aberto: { $files } ({ $reasons })

status-ready = Pronto
status-saved-syntax = sintaxe salva em { $file }
status-saved-chart = gráfico salvo em { $file }
status-exported = resultados exportados para { $file }
status-chart-no-picture = este tipo de gráfico ainda não tem imagem
status-undone = desfeito: { $syntax }
status-redone = refeito: { $syntax }
status-wait-to-delete-output = espere a execução terminar para excluir resultados
status-wait-for-new-data = espere a execução terminar para iniciar novos dados
status-opening = Abrindo { $file }
status-running = Executando { $what }
status-waiting = { $count } em espera
status-warnings =
    { $count ->
        [one] { $count } aviso, veja o registro
       *[other] { $count } avisos, veja o registro
    }
status-split-layered = Dividido por { $variables } (em camadas)
status-split-separate = Dividido por { $variables } (separado)
status-filter = Filtro: { $name }
status-weight = Ponderação: { $name }

log-title = Registro
log-copy-syntax = Copiar sintaxe
log-undone = { $summary }; desfeito
log-warning = aviso: { $warning }

unsaved-quit = Salvar as alterações antes de fechar?
unsaved-syntax = Salvar antes as alterações da sintaxe?
unsaved-output = Salvar antes os resultados?
unsaved-data = Salvar antes as alterações dos dados?
unsaved-data-item = Dados: { $name }
unsaved-dataset-no-file = { $name }, ainda não salvo em arquivo
unsaved-no-file = ainda não salvo em arquivo
unsaved-syntax-item = Sintaxe: { $name }
unsaved-output-file = Resultados: { $name } ({ $file })
unsaved-output-no-file = Resultados: { $name }, ainda não salvos em arquivo

about-title = Sobre o Statscraft
about-version = Versão { $version }
about-what = Estatística com uma linguagem de comandos, sobre arquivos de dados .sav.
about-license = Licença: MIT
about-source = Código-fonte
about-themes = Temas de cores
about-fonts = Fontes

import-sheet = Planilha
import-names-first-row = Ler os nomes das variáveis da primeira linha
import-range = Intervalo
import-whole-sheet = planilha inteira
import-delimiter = Delimitador
import-comma = Vírgula
import-semicolon = Ponto e vírgula
import-tab = Tabulação
import-names-first-line = Ler os nomes das variáveis da primeira linha
import-first-line = Primeira linha

# The update bar under the menu.
update-checking = Verificando atualizações
update-up-to-date = O Statscraft { $version } está atualizado.
update-no-release = Nenhuma versão do Statscraft foi publicada ainda.
update-check-failed = A verificação de atualizações falhou: { $error }
update-failed = A atualização falhou: { $error }
update-available = O Statscraft { $version } está disponível (você tem a { $current }).
update-release-notes = Notas da versão
update-unmanaged = Esta cópia é executada a partir de { $folder }, que a atualização não consegue substituir: instale a nova versão do mesmo modo que instalou esta, ou use o .deb ou o tarball das notas da versão.
update-download = Baixar
update-mac-replace = Depois substitua o Statscraft.app pelo que está no download.
update-now = Atualizar agora
update-windows-restart = A janela fecha e abre de novo: salve seu trabalho antes.
update-later = Depois
update-downloading = Baixando e verificando o Statscraft { $version }
update-installed = O Statscraft { $version } está instalado. Reinicie a janela para usá-lo; salve seu trabalho antes.
update-restart-now = Reiniciar agora
update-saved = O novo pacote foi verificado e salvo como { $file }. Instale-o em um terminal com
update-copy-command = Copiar comando
update-hint-windows = Baixa o instalador e o confere com as somas de verificação da versão. Depois a janela fecha, o instalador atualiza o Statscraft e abre a janela de novo.
update-hint-programs = Baixa os novos programas, confere-os com as somas de verificação da versão e substitui os que estão em { $folder }.
update-hint-deb = Baixa o pacote para a sua pasta Downloads, confere-o com as somas de verificação da versão e o instala; o sistema pede sua senha.
