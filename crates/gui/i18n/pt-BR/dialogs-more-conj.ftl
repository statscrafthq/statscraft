# More dialogs, part conj (filled by key; see dialogs-more.ftl for the shared ones).
# Conjoint, neural networks, correspondence, categorical regression and PCA, multiple correspondence.

## Conjoint: titles and messages

more-conj-title-generate = Gerar desenho ortogonal
more-conj-title-display = Exibir desenho ortogonal
more-conj-title-conjoint = Análise conjunta
more-conj-give-name = dê um nome para { $what }
more-conj-bad-factor-name = { $name } não pode nomear um fator
more-conj-factor-n = fator { $n }
more-conj-named-twice = { $name } foi nomeado duas vezes
more-conj-levels-count = { $name } precisa de 2 a 9 níveis
more-conj-level-number = o nível { $n } de { $name } precisa de um número
more-conj-level-twice = { $name } tem o nível { $value } duas vezes
more-conj-too-many-levels = os fatores têm mais de 90 níveis no total
more-conj-what-minimum-cases = o número mínimo de casos
more-conj-what-holdout-cases = o número de casos de reserva
more-conj-what-minimum = o mínimo
more-conj-what-holdout = o total de reserva
more-conj-more-than-combinations = { $what }: maior que as { $full } combinações dos níveis
more-conj-what-seed = a semente
more-conj-seed-max = a semente deve ser no máximo 1999999999
more-conj-choose-plan-out = escolha o arquivo do plano
more-conj-active-not-factors = as variáveis dos dados ativos não são estes fatores: substitua os dados ou salve em um arquivo
more-conj-give-responses = informe as variáveis de resposta
more-conj-not-variable-name = { $name } não é um nome de variável
more-conj-choose-plan-file = escolha o arquivo do plano
more-conj-choose-data-file = escolha o arquivo de dados
more-conj-active-both = os dados ativos não podem ser o plano e as respostas ao mesmo tempo: use um arquivo para um deles
more-conj-not-factor-name = { $name } não é um nome de fator
more-conj-listed-twice = { $name } aparece duas vezes na lista
more-conj-not-in-plan = { $name } não é um fator do plano
more-conj-ideal-levels = { $name } tem { $levels } níveis; IDEAL e ANTIIDEAL exigem pelo menos três

## Conjoint: choices

more-conj-replace-active = Substituir os dados ativos
more-conj-save-file = Salvar em um arquivo de dados
more-conj-add-active = Adicionar aos dados ativos (suas variáveis devem ser estes fatores)
more-conj-format-list = Uma lista dos perfis
more-conj-format-card = Um cartão para cada perfil
more-conj-format-both = A lista e os cartões
more-conj-record-score = Uma pontuação para cada perfil (maior é melhor)
more-conj-record-rank = Um posto para cada perfil (1 é o melhor)
more-conj-record-sequence = Os números dos perfis, do melhor ao pior
more-conj-model-discrete = Discreto: uma utilidade para cada nível
more-conj-model-linear = Linear: a utilidade sobe ou desce com o valor
more-conj-model-ideal = Ponto ideal: melhor em um valor intermediário
more-conj-model-antiideal = Ponto anti-ideal: pior em um valor intermediário
more-conj-direction-none = Sem expectativa
more-conj-direction-more = Mais é melhor
more-conj-direction-less = Menos é melhor
more-conj-print-all = Análise e simulações
more-conj-print-analysis = Somente a análise
more-conj-print-simulation = Somente as simulações
more-conj-print-none = Nada
more-conj-plot-none = Sem gráficos
more-conj-plot-summary = Gráficos do grupo
more-conj-plot-subject = Gráficos de cada sujeito
more-conj-plot-all = Ambos

## Conjoint: dialog

more-conj-active-data = Os dados ativos
more-conj-a-data-file = Um arquivo de dados
more-conj-factor-of = Fator { $n } de { $count }
more-conj-previous = Anterior
more-conj-next = Próximo
more-conj-new-factor = Novo fator
more-conj-remove-factor = Remover fator
more-conj-name = Nome
more-conj-label = Rótulo
more-conj-levels-hint = Níveis: um número e, se quiser, um rótulo para exibi-lo
more-conj-value = Valor
more-conj-remove-level = Remover o nível
more-conj-add-level = Adicionar nível
more-conj-plan = Plano
more-conj-fewest-profiles = Mínimo de perfis
more-conj-fewest-hint = Vazio gera o menor plano balanceado; mais perfis são gerados quando o plano comporta
more-conj-holdout-profiles = Perfis de reserva
more-conj-mix-holdouts = Misturar os perfis de reserva entre os perfis do plano
more-conj-random-seed = Semente aleatória
more-conj-seed-hint = Vazio usa a semente da sessão; a mesma semente gera o mesmo plano novamente
more-conj-put-plan = Colocar o plano
more-conj-file = Arquivo
more-conj-display-hint = Mostra os perfis dos dados ativos, de um plano gerado ou de um digitado
more-conj-display-factors = Fatores (vazio mostra todos os fatores)
more-conj-format = Formato
more-conj-title-lines = Título (uma linha cada)
more-conj-footer-lines = Rodapé (uma linha cada)
more-conj-card-hint = Em um cartão, )CARD em uma linha é substituído pelo número do perfil
more-conj-cards-file = Gravar os cartões em um arquivo de texto em vez de exibi-los (opcional)
more-conj-text-file = Arquivo de texto
more-conj-responses-in = As respostas estão em
more-conj-how-recorded = Como as respostas são registradas
more-conj-response-variables = Variáveis de resposta
more-conj-responses-hint = Uma para cada perfil avaliado do plano, na ordem do plano; TO é permitido
more-conj-subject = Variável de sujeito (opcional)
more-conj-subject-hint = Casos consecutivos com um mesmo valor formam um sujeito; sem ela, todos os casos formam um só
more-conj-left-out-discrete = Um fator omitido é analisado como discreto
more-conj-add-plan-factors = Adicionar os fatores do plano
more-conj-remove = Remover
more-conj-print = Imprimir
more-conj-summary-only = Somente as tabelas do grupo, não as de cada sujeito
more-conj-utilities = Salvar as utilidades de cada sujeito em um arquivo de dados (opcional)
more-conj-add-picked = Adicionar escolhidos

## Neural networks: choices

more-nn-level-data = A partir dos dados
more-nn-standardized = Padronizado
more-nn-normalized = Normalizado (0 a 1)
more-nn-adjnormalized = Normalizado ajustado (-1 a 1)
more-nn-none = Nenhum
more-nn-default = Padrão
more-nn-network-info = Informações da rede
more-nn-model-summary = Resumo do modelo
more-nn-classification = Classificação
more-nn-parameter-estimates = Estimativas dos parâmetros
more-nn-importance = Importância das variáveis
more-nn-network-diagram = Diagrama da rede
more-nn-predicted-by-observed = Previsto por observado
more-nn-residual-by-predicted = Resíduo por previsto
more-nn-roc = Curva ROC
more-nn-gain = Ganhos cumulativos
more-nn-lift = Lift
more-nn-tanh = Tangente hiperbólica
more-nn-sigmoid = Sigmoide
more-nn-default-dependents = Padrão para as dependentes
more-nn-identity = Identidade
more-nn-softmax = Softmax
more-nn-batch = Lote
more-nn-online = Online
more-nn-minibatch = Minilote
more-nn-default-training = Padrão para o tipo de treinamento
more-nn-gradient-descent = Gradiente descendente
more-nn-scaled-conjugate = Gradiente conjugado escalonado
more-nn-nrbf = Função de base radial normalizada
more-nn-orbf = Função de base radial ordinária

## Neural networks: messages

more-nn-bad-name = { $name } não pode nomear { $what }
more-nn-need-dependent = adicione pelo menos uma variável dependente
more-nn-need-predictor = adicione pelo menos um fator ou covariável
more-nn-two-roles = { $name } tem dois papéis; mantenha-a em um só
more-nn-dependents = Variáveis dependentes
more-nn-give = informe { $what }
more-nn-what-training = a parcela de treinamento
more-nn-what-testing = a parcela de teste
more-nn-what-holdout = a parcela de reserva
more-nn-what-predicted = um valor previsto
more-nn-what-pseudoprob = uma pseudoprobabilidade
more-nn-what-fewest-units = o mínimo de unidades
more-nn-what-most-units = o máximo de unidades
more-nn-units-order = o mínimo de unidades deve ser menor que o máximo
more-nn-what-units = o número de unidades
more-nn-give-layer-units = informe o número de unidades de cada camada
more-nn-online-gradient = o treinamento online e o de minilote usam gradiente descendente
more-nn-what-batch = o tamanho do minilote
more-nn-what-steps = os passos sem melhoria
more-nn-what-time = o limite de tempo
more-nn-what-passes = o máximo de passagens
more-nn-units-above = o mínimo de unidades é maior que o máximo
more-nn-give-units = informe o número de unidades
more-nn-what-overlap = a sobreposição
more-nn-overlap-positive = a sobreposição deve ser maior que 0

## Neural networks: dialog

more-nn-dependents-are = As dependentes são
more-nn-rescaling = Reescalonamento
more-nn-scale-dependents = Reescalonar dependentes
more-nn-random-training = Ao acaso, treinamento
more-nn-testing = teste
more-nn-holdout = reserva
more-nn-by-variable = Por uma variável (acima de 0 treina, 0 testa, abaixo de 0 reserva)
more-nn-tables = Tabelas
more-nn-charts = Gráficos
more-nn-predicted = Valor ou categoria previstos
more-nn-names = Nomes, um por dependente
more-nn-names-hint = Se vazio, os nomes são os do próprio comando
more-nn-pseudoprob = Pseudoprobabilidades das dependentes categóricas
more-nn-roots = Raízes dos nomes, uma por dependente
more-nn-architecture = Arquitetura
more-nn-units-from = Escolher as unidades de uma camada, de
more-two-to = a
more-nn-set-layers = Definir as camadas eu mesmo
more-nn-hidden-layers = Camadas ocultas
more-nn-auto-units = Deixar o comando escolher as unidades
more-nn-units-layer-1 = Unidades na camada 1
more-nn-layer-2 = camada 2
more-nn-hidden-units = Unidades ocultas
more-nn-output-units = Unidades de saída
more-nn-training = Treinamento
more-nn-batch-size = Tamanho do minilote
more-nn-batch-hint = Se vazio, o tamanho é escolhido a partir do número de casos
more-nn-optimization = Otimização
more-nn-stop-after = Parar após
more-nn-steps = passos sem um novo erro mínimo
more-nn-minutes = minutos (vazio: sem limite de tempo)
more-nn-passes = passagens pelos dados (vazio: pelo número de pesos)
more-nn-search-units = Buscar o número de unidades, de
more-nn-search-hint = Deixe ambos vazios para o comando definir os limites
more-nn-fixed-units = Número fixo de unidades
more-nn-overlap = Sobreposição das unidades (vazio: automática)

## Correspondence: choices

more-corr-chi-square = Qui-quadrado
more-corr-euclid-both = Euclidiana, médias de linhas e colunas removidas
more-corr-euclid-row = Euclidiana, médias das linhas removidas
more-corr-euclid-column = Euclidiana, médias das colunas removidas
more-corr-euclid-row-totals = Euclidiana, totais de linha iguais, médias das linhas removidas
more-corr-euclid-column-totals = Euclidiana, totais de coluna iguais, médias das colunas removidas
more-corr-symmetrical = Simétrica
more-corr-principal = Principal
more-corr-row-principal = Principal por linhas
more-corr-column-principal = Principal por colunas
more-corr-custom = Valor personalizado
more-corr-table = Tabela de correspondência
more-corr-row-profiles = Perfis das linhas
more-corr-column-profiles = Perfis das colunas
more-corr-row-overview = Visão geral dos pontos das linhas
more-corr-column-overview = Visão geral dos pontos das colunas
more-corr-row-confidence = Confiança dos pontos das linhas
more-corr-column-confidence = Confiança dos pontos das colunas
more-corr-row-points = Pontos das linhas
more-corr-column-points = Pontos das colunas
more-corr-row-transformed = Categorias das linhas transformadas
more-corr-column-transformed = Categorias das colunas transformadas

## Correspondence: messages

more-corr-give-smallest = informe o menor valor de categoria de { $name }
more-corr-smallest-whole = o menor valor de categoria de { $name } deve ser um número inteiro
more-corr-give-largest = informe o maior valor de categoria de { $name }
more-corr-largest-whole = o maior valor de categoria de { $name } deve ser um número inteiro
more-corr-smallest-above = o menor valor de categoria de { $name } é maior que o maior
more-corr-too-many = o intervalo de { $name } contém mais de 10000 categorias
more-corr-supplementary-many = { $name } tem mais de 200 categorias suplementares
more-corr-equal-many = { $name } tem mais de 200 categorias em grupos iguais
more-corr-group-two = o grupo igual { $group } de { $name } precisa de pelo menos duas categorias
more-corr-two-active = { $name } precisa de pelo menos duas categorias ativas (um grupo igual conta como uma)
more-corr-choose-row = escolha a variável das linhas
more-corr-choose-column = escolha a variável das colunas
more-corr-string = { $name } é de texto; o comando precisa de números
more-corr-both = { $name } não pode ser ao mesmo tempo a variável das linhas e a das colunas
more-corr-dimensions-below = o número de dimensões deve ser menor que 1000000000
more-corr-what-normalization = o valor de normalização
more-corr-normalization-range = o valor de normalização vai de -1 a 1
more-corr-what-permuted = as dimensões das tabelas permutadas
more-corr-permuted-below = as dimensões das tabelas permutadas devem ser menores que 1000000000
more-corr-label-length = o comprimento do rótulo é um número inteiro, 0 ou maior
more-corr-range-two = representar um intervalo de dimensões exige pelo menos duas
more-corr-what-first = a primeira dimensão representada
more-corr-first-below = a primeira dimensão representada deve ser menor que o número de dimensões ({ $dims })
more-corr-what-last = a última dimensão representada
more-corr-last-range = a última dimensão representada deve ser maior que a primeira e no máximo { $dims }

## Correspondence: dialog

more-corr-row-variable = Variável das linhas
more-corr-column-variable = Variável das colunas
more-corr-row-categories = Categorias das linhas
more-corr-column-categories = Categorias das colunas
more-corr-dimensions = Dimensões na solução
more-corr-distance = Distância
more-corr-normalization = Normalização
more-corr-custom-hint = Um valor personalizado vai de -1 (principal por colunas) a 1 (principal por linhas)
more-corr-permuted = Tabelas permutadas, até a dimensão
more-corr-not-principal = Não representado com normalização principal
more-corr-longest-label = Rótulo mais longo, vazio para rótulos completos
more-corr-only-dimensions = Somente dimensões de
more-corr-to = a
more-corr-last-hint = Uma última dimensão vazia representa até a mais alta
more-corr-range-from = Intervalo de
more-corr-choose-first = Escolha a variável e informe seu intervalo primeiro
more-corr-give-range = Informe o menor e o maior valor de categoria
more-corr-active = Ativa
more-corr-supplementary = Suplementar
more-corr-equal-group = Grupo igual { $group }

## Categorical PCA: choices

more-catpca-spline-ordinal = Spline ordinal
more-catpca-spline-nominal = Spline nominal
more-catpca-multiple-nominal = Nominal múltipla
more-catpca-numeric = Numérica
more-catpca-own-start = O início próprio do comando
more-catpca-start-file = Começar de um arquivo
more-catpca-fixed-file = Fixa em um arquivo
more-catpca-rotation-none = Nenhuma
more-catpca-direct-oblimin = Oblimin direto
more-catpca-corr-quantified = Correlações das variáveis quantificadas
more-catpca-descriptives = Descritivas
more-catpca-loadings = Cargas dos componentes
more-catpca-corr-original = Correlações das variáveis originais
more-catpca-quantifications = Quantificações de categorias
more-catpca-vaf = Variância explicada
more-catpca-object-points = Pontos dos objetos
more-catpca-category-points = Pontos das categorias
more-catpca-joint-category-points = Pontos conjuntos das categorias
more-catpca-transformations = Transformações
more-catpca-residuals = Resíduos
more-catpca-biplot = Biplot
more-catpca-triplot = Triplot
more-catpca-projected-centroids = Centroides projetados
more-catpca-quantified-variables = Variáveis quantificadas
more-catpca-approximations = Aproximações
more-catpca-recoded-data = Dados recodificados

## Categorical PCA: messages

more-catpca-what-degree = o grau do spline de { $name }
more-catpca-degree-range = o grau do spline de { $name } vai de 1 a { $most }
more-catpca-what-knots = os nós internos de { $name }
more-catpca-fixed-no-cases = uma configuração fixa não aceita casos suplementares
more-catpca-fixed-no-variables = uma configuração fixa não aceita variáveis suplementares
more-catpca-choose-configuration = escolha o arquivo de configuração
more-catpca-fixed-scale = uma configuração fixa mantém a própria escala; deixe a normalização em principal por variável
more-catpca-rotation-dimensions = uma rotação precisa de pelo menos duas dimensões
more-catpca-rotation-variables = uma rotação precisa de duas variáveis ativas que não sejam nominais múltiplas
more-catpca-what-kappa = o kappa do promax
more-catpca-kappa-range = o kappa do promax vai de 1 até menos de 10000
more-catpca-what-delta = o delta do oblimin
more-catpca-delta-range = o delta do oblimin é no máximo 0,8
more-catpca-choose-projected = escolha a variável cujos centroides serão projetados
more-catpca-projected-onto = centroides projetados precisam de uma variável que não seja nominal múltipla para receber a projeção

## Categorical PCA: dialog

more-catpca-analysis-variables = Variáveis de análise
more-catpca-scaling-level = Nível de escalonamento
more-catpca-degree = grau
more-catpca-knots = nós
more-catpca-spline-hint = Um spline tem grau a partir de 1 e nós internos a partir de 0
more-catpca-labeling-variables = Variáveis de rotulagem (opcional)
more-catpca-labeling-hint = Não são analisadas; rotulam os objetos ou são listadas ao lado dos escores dos objetos
more-catpca-supplementary-cases = Casos suplementares
more-catpca-cases-hint = Números de casos, intervalos como 4-9; são posicionados após o ajuste
more-catpca-configuration-file = Arquivo de configuração
more-catpca-configuration-hint = Suas primeiras variáveis numéricas dão os escores, uma por dimensão e caso
more-catpca-rotation = Rotação
more-catpca-method = Método
more-catpca-rotation-hint = Kappa do promax de 1 até menos de 10000; delta do oblimin no máximo 0,8
more-catpca-kaiser = Normalização de Kaiser
more-catpca-sort-loadings = Ordenar cargas por tamanho
more-catpca-root-hint = Variáveis nominais múltiplas mantêm 3 caracteres da raiz das variáveis quantificadas
more-catpca-write-files = Salvar em arquivos
more-catpca-not-independent = Não representado com normalização independente
more-catpca-biplot-centroids = Biplot com centroides em vez de cargas
more-catpca-project-centroids = Projetar os centroides de
more-catpca-choose = escolher
more-catpca-object-labels = Pontos dos objetos rotulados por (nenhuma: números dos casos)
more-catpca-loadings-of = Cargas de
more-catpca-onto = Sobre os vetores de
more-catpca-plot-of = { $plot } de
more-catpca-loading-centroids = Com centroides das variáveis nominais múltiplas
more-catpca-biplot-labels = Objetos do biplot rotulados por (nenhuma: números dos casos)
more-catpca-triplot-labels = Objetos do triplot rotulados por (nenhuma: números dos casos)
more-catpca-none-checked = Sem nenhuma variável marcada, representa todas as variáveis que o gráfico pode mostrar
more-catpca-dimensions-hint = Somente variáveis nominais múltiplas têm mais de uma dimensão para representar

## Categorical regression

more-catreg-leave-out = Omitir o caso
more-catreg-fill-mode = Preencher com a moda
more-catreg-fill-category = Preencher com uma categoria extra
more-catreg-numerical-first = Ajustar antes todas as variáveis como numéricas
more-catreg-standardized = A partir dos códigos padronizados
more-catreg-penalty-none = Nenhuma
more-catreg-elastic-net = Elastic net
more-catreg-resample-none = Nenhuma
more-catreg-cross-validation = Validação cruzada
more-catreg-model-summary = Resumo do modelo
more-catreg-coefficients = Coeficientes
more-catreg-anova = Análise de variância
more-catreg-corr-quantified = Correlações dos preditores quantificados
more-catreg-corr-original = Correlações dos preditores originais
more-catreg-penalty-table = Tabela de penalidades (com uma penalidade)
more-catreg-predicted = Valores previstos
more-catreg-what-start = o início da penalidade { $penalty }
more-catreg-what-stop = o fim da penalidade { $penalty }
more-catreg-what-step = o passo da penalidade { $penalty }
more-catreg-penalty-range = as penalidades { $penalty } precisam de 0 <= início <= fim e um passo positivo (0 somente quando o fim é igual ao início)
more-catreg-penalty-many = as penalidades { $penalty } têm valores demais
more-catreg-set-dependent = defina a variável dependente
more-catreg-add-independent = adicione pelo menos uma variável independente
more-catreg-dependent-twice = { $name } não pode ser também uma variável independente
more-catreg-what-convergence = o critério de convergência
more-catreg-convergence-range = o critério de convergência vai de 0,000001 a 0,1
more-catreg-what-folds = o número de dobras
more-catreg-what-samples = o número de amostras
more-catreg-dependent = Variável dependente
more-catreg-independents = Variáveis independentes
more-catreg-variable = Variável
more-catreg-recode = Recodificar
more-catreg-even-counts = contagens iguais
more-catreg-width = largura
more-catreg-codes-hint = Os códigos são números inteiros a partir de 1; frações são divididas em 7 grupos, a menos que sejam recodificadas
more-catreg-stop-fit = Parar quando o ajuste melhorar menos que
more-catreg-convergence-hint = De 0,000001 a 0,1
more-catreg-start = Início
more-catreg-penalty = Penalidade
more-catreg-penalties = Penalidades
more-catreg-range-hint = Cada valor do início ao fim, de passo em passo, gera um modelo
more-catreg-prediction-error = Erro de previsão
more-catreg-folds = Dobras
more-catreg-samples = Amostras
more-catreg-resample-hint = Vazio: 10 dobras ou 50 amostras
more-catreg-needs-penalty = A tabela de penalidades precisa de uma penalidade
more-catreg-quantifications-of = Quantificações de
more-catreg-none-checked = Nenhuma marcada: todas as variáveis
more-catreg-residuals-predictors = Resíduos dos preditores
more-catreg-coefficients-penalty = Coeficientes por penalidade
more-catreg-none-checked-list = Nenhuma marcada em uma lista: todas as variáveis
more-catreg-range-from = { $penalty }: de
more-catreg-by = passo

## Multiple correspondence

more-mca-discrimination = Medidas de discriminação
more-mca-objects-centroids = Objetos e centroides
more-mca-biplot-centroids = Centroides do biplot de
more-mca-none-checked = Sem nenhuma variável marcada, representa todas as variáveis de análise
