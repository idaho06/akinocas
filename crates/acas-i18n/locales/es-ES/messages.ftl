### Spanish: status messages.

msg-library-added =
    { $title }: { $count ->
        [one] 1 definición añadida
       *[other] { $count } definiciones añadidas
    }

## Refusals and the app's commands

msg-busy = calculando… (Esc cancela)
msg-not-available = { $name }: todavía no está disponible
msg-unknown-command = orden desconocida { $id }
msg-not-in-mode = { $name }: no disponible en el modo { $mode }
msg-no-entry-highlighted = { $name }: no hay ninguna entrada resaltada
msg-not-a-comment = { $name }: la entrada no es un comentario
msg-is-a-comment = { $name }: la entrada es un comentario
msg-declaration-no-value = { $name }: una declaración no tiene valor
msg-not-a-relation = { $name }: no es una relación
msg-edit-comment-failed = Editar comentario: { $error }
msg-edit-comment-empty = Editar comentario: el comentario está vacío
msg-edit-comment-no-quote = Editar comentario: un comentario empieza por "
msg-theme = Tema: { $theme }
msg-move-up-first = Subir entrada: ya es la primera entrada
msg-move-down-last = Bajar entrada: ya es la última entrada
msg-nothing-to-undo = No hay nada que deshacer
msg-nothing-to-redo = No hay nada que rehacer
msg-reevaluate-failed = Reevaluar: { $error }
msg-reevaluate-cannot = Reevaluar: { $command } no se puede volver a ejecutar
msg-reevaluate-gone = Reevaluar: la entrada de partida ya no existe
msg-part-gone = la parte ya no existe
msg-no-link = { $name }: el comentario no tiene ningún enlace
msg-link-deleted = Seguir enlace: la entrada se ha borrado
msg-typed = tecleada
msg-no-result = el motor no ha dado ningún resultado
msg-aborted = interrumpido
msg-engine-unavailable = motor no disponible: { $reason }
msg-copy-session-empty = Copiar sesión: la sesión está vacía
msg-copy-plot-nothing = Copiar gráfica: no hay nada que copiar
msg-copy-plot-hidden = Copiar gráfica: muestra antes el panel de la gráfica
msg-copy-plot-pane-hidden = Copiar gráfica: el panel de la gráfica está oculto
msg-pane-hidden = el panel de la gráfica está oculto
msg-copied-plot = Gráfica copiada

## Plot

msg-plot-failed = Gráfica: { $reason }
msg-plot-range-queued = Gráfica: el formulario del intervalo se abre al cerrar este
msg-trace-no-curves = Recorrer curva: no hay curvas
msg-trace-failed = Recorrer curva: { $error }
msg-trace-implicit = Recorrer curva: no sirve para curvas implícitas
msg-trace-points = Recorrer curva: no sirve para conjuntos de puntos
msg-trace-discrete = Recorrer curva: no sirve para curvas discretas
msg-must-be-more = debe ser mayor que { $label }
msg-range-narrow = el intervalo es demasiado estrecho

## Forms

msg-check-form = { $name }: revisa el formulario
msg-whole-number = un número entero de { $min } a { $max }
msg-both-bounds = indica los dos límites o ninguno
msg-no-entry = no existe la entrada { $entry }
msg-variable-name = un nombre de variable
msg-variable-names = nombres de variables separados por comas
msg-value-needed = hace falta un valor
msg-an-expression = una expresión
msg-complex-no-interval = Complejo no admite intervalo
msg-interval-example = un intervalo como (1, inf)
msg-function-name = un nombre de función
msg-one-parameter = al menos un parámetro
msg-distinct-variables = nombres de variables distintos separados por comas
msg-expression-not-relation = una expresión, no una relación
msg-declare-failed = Declarar: { $error }
msg-prefs-saved = Preferencias guardadas
msg-prefs-reset = Preferencias restablecidas
msg-radix = Base numérica: entrada { $input }, salida { $output }
msg-precision = Precisión: { $precision }, { $digits }
msg-digits =
    { $count ->
        [one] 1 cifra
       *[other] { $count } cifras
    }
msg-default-digits = cifras predeterminadas

## Demos

msg-demo-stopped = Demostración detenida
msg-demo-finished = Demostración terminada
msg-demo-playing = ya se está reproduciendo una demostración
msg-demo-not-comment = no es un comentario
msg-demo-not-expression = la entrada debe ser una expresión
msg-unknown-demo = demostración desconocida { $id }

## Files and exports

msg-purpose-save = Guardar
msg-purpose-open = Abrir
msg-purpose-export-latex = Exportar LaTeX
msg-purpose-export-plot = Exportar gráfica
msg-purpose-export-view = Exportar vista
msg-session-empty = la sesión está vacía
msg-nothing-to-export = no hay nada que exportar
msg-export-plot-format = Exportar gráfica: usa .svg o .png
msg-export-plot-hidden = Exportar gráfica: muestra antes el panel de la gráfica
msg-export-view-format = Exportar vista: usa .png
msg-dialog-open = Ya hay un cuadro de diálogo de archivo abierto
msg-exported = Exportado { $name }
msg-saved = Guardado { $name }
msg-opened = Abierto { $name }
msg-plot-view-reset = vista de la gráfica restablecida
msg-no-recent = No hay archivos recientes
msg-open-failed = Abrir: { $reason }
msg-open-changed = Abrir: la sesión ha cambiado; abre el archivo de nuevo
msg-could-not-read = Abrir { $name }: no se ha podido leer { $parts }
msg-and-more = y { $count } más
msg-list-and = { $first } y { $last }
msg-count-entries =
    { $count ->
        [one] 1 entrada
       *[other] { $count } entradas
    }
msg-count-curves =
    { $count ->
        [one] 1 curva
       *[other] { $count } curvas
    }
msg-count-options =
    { $count ->
        [one] 1 opción de orden
       *[other] { $count } opciones de orden
    }
msg-entries-kept =
    { $count ->
        [one] 1 entrada conservada como comentario
       *[other] { $count } entradas conservadas como comentarios
    }
msg-entries-ignored =
    { $count ->
        [one] 1 entrada ignorada
       *[other] { $count } entradas ignoradas
    }
msg-curves-left-out =
    { $count ->
        [one] 1 curva omitida
       *[other] { $count } curvas omitidas
    }
msg-entries-as-typed =
    { $count ->
        [one] 1 entrada queda como tecleada
       *[other] { $count } entradas quedan como tecleadas
    }
msg-part-origin = #{ $number } (cómo se creó)
msg-part-curve = curva { $number }
msg-recent-failed = archivos recientes: { $reason }
msg-preferences-failed = preferencias: { $reason }

## Library

msg-library-present = { $title }: ya está en la sesión
msg-library-also-present =
    { $count ->
        [one] , 1 ya estaba en la sesión
       *[other] , { $count } ya estaban en la sesión
    }
msg-already-defined = { $title }: { $name } ya está definido{ $at }; borra antes esa entrada
msg-already-declared = { $title }: { $name } ya está declarado{ $at }; borra antes esa entrada
msg-in-entry = {" "}en { $entry }
msg-unknown-topic = tema de biblioteca desconocido { $id }

## Parse errors and their hints

msg-parse-at = { $error } en los bytes { $start }..{ $end }
msg-parse-unexpected-end = la entrada termina antes de tiempo
msg-parse-unexpected-token = símbolo inesperado
msg-parse-chained-relation = las relaciones no se pueden encadenar
msg-parse-ambiguous-argument = argumento de función ambiguo: usa paréntesis
msg-parse-missing-argument = la función necesita un argumento
msg-parse-define-not-top-level = `:=` solo se puede escribir una vez y en el nivel superior
msg-parse-bad-declaration = una declaración es nombre :∈ Real, Integer o Complex, opcionalmente con un intervalo como (0, inf), [0, inf), (-inf, 0), (-inf, 0] o (1, inf)
msg-parse-bad-definition-target = el lado izquierdo de `:=` debe ser un nombre o f(x, …)
msg-parse-duplicate-parameter = los nombres de los parámetros deben ser distintos
msg-parse-reserved-name = este nombre está reservado
msg-parse-unknown-entry = no existe la entrada #{ $n }
msg-parse-relation-operand = aquí no se puede usar una relación
msg-parse-unknown-sign = signo del factor desconocido: multiplica o divide solo por un número distinto de cero
msg-parse-mixed-relations = estas relaciones no se pueden combinar
msg-parse-too-deep = la entrada está anidada a demasiada profundidad
msg-parse-too-large = la expresión es demasiado grande para construirla
msg-parse-limit-direction = la dirección de un límite debe ser left o right
msg-parse-argument-count = { $name } no admite { $found } argumentos
msg-parse-condition-not-relation = las condiciones de piecewise deben ser relaciones
msg-parse-not-a-condition = `and` y `or` unen condiciones, como x > 0
msg-parse-not-implemented = `{ $name }` no está implementada en AkinoCAS
msg-lex-unexpected-character = carácter inesperado { $character }
msg-lex-bad-number = número mal escrito
msg-lex-invalid-digit = dígito no válido en base { $base }
msg-lex-missing-entry-number = después de `#` debe ir un número de entrada
msg-lex-superscript = a una potencia en superíndice no le puede seguir otra potencia ni `!`
msg-lex-bangs = tres o más `!` seguidos son ambiguos: usa paréntesis, como en `(n!!)!` o `(n!)!!`
msg-lex-number-too-large = número demasiado grande: la potencia de diez está limitada a ±100000
msg-lex-name-too-long = nombre demasiado largo: como máximo 255 caracteres
msg-hint-write-either = escribe { $first } o { $second }
msg-hint-write = escribe { $reading }
msg-hint-definition-alone = una definición debe ser toda la entrada: nombre := valor
msg-hint-entry-range = las entradas van de #{ $first } a #{ $last }
msg-hint-no-entries = todavía no hay entradas
msg-hint-reserved-constant = `{ $name }` es { $meaning }

## Input warnings

msg-warn-subscript = ¿querías el subíndice { $name }?
msg-warn-subscripts = ¿querías los subíndices { $names } y { $last }?
msg-warn-log-base = ¿querías `{ $call }`?
msg-warn-index-subscript = `{ $name }` es un solo nombre, el mismo para todo `{ $index }`
msg-warn-xor = `xor` es un producto: AkinoCAS solo tiene `and` y `or`
msg-warn-not = `not` es un producto: escribe la relación opuesta, como x <= 0 para x > 0
msg-warn-product = `{ $name }` no es una función, así que `{ $call }` es un producto
msg-warn-define-first = `{ $name }` no es una función; defínela primero
msg-warn-define-with = `{ $name }` no es una función; defínela con `{ $name }({ $args }) := …`
msg-warn-library-one = ¿querías la función `{ $name }`? Cárgala desde { $paths }
msg-warn-library-alias = ¿querías la función { $names }? Cárgalas desde { $paths }
msg-or = { $first } o { $second }

## Plot and file errors

msg-plot-unsupported = no se puede representar { $what }
msg-plot-free-variable = no se puede representar: { $name } no es una variable de la gráfica
msg-plot-not-finite = no es una constante finita
msg-file-wrong-format = no es un archivo de sesión de AkinoCAS: formato { $found }, se esperaba "akinocas-session"
msg-file-newer-version = este archivo de sesión usa la versión { $found } del formato, más nueva que la que lee este AkinoCAS ({ $supported }); actualiza AkinoCAS
msg-file-unknown-version = versión { $found } del formato de sesión desconocida (este AkinoCAS lee la versión { $read })
msg-file-duplicate-id = identificador de entrada repetido { $id }
msg-file-plot = gráfica ilegible: { $detail }
msg-file-serialize = no se puede escribir la sesión: { $detail }

## Preferences and key map

msg-pref-not-table = { $value } no es una tabla
msg-pref-unknown-name = { $value } no es un nombre conocido
msg-pref-not-string = { $value } no es un texto
msg-pref-out-of-range = { $value } no está en { $min }..={ $max }
msg-pref-not-integer = { $value } no es un número entero
msg-pref-not-boolean = { $value } no es un booleano
msg-pref-unknown-font = fuente desconocida { $value }
msg-keymap-issue = mapa de teclas: { $reason }
msg-keymap-not-toml = el mapa de teclas no es TOML válido: { $detail }
msg-keymap-unknown-command = orden desconocida `{ $id }`
msg-keymap-bad-value = `{ $id }`: se esperaba una secuencia de teclas o una lista de ellas
msg-keymap-bad-chord = `{ $command }`: tecla incorrecta `{ $keys }`: { $error }
msg-keymap-conflict = { $mode }: `{ $keys }` es `{ $kept }`, ya no `{ $dropped }`
msg-keymap-prefix-conflict = { $mode }: `{ $keys }` de `{ $kept }` choca con un atajo de `{ $dropped }`
msg-chord-empty = tecla vacía
msg-chord-modifier = modificador desconocido `{ $name }`
msg-chord-key = tecla desconocida `{ $name }`

## The meanings of the reserved constants, and what a plot refuses

constant-the-imaginary-unit-1df25705 = la unidad imaginaria
constant-the-number-pi-f336fdbc = el número pi
constant-the-undirected-infinity-e4d9f531 = el infinito sin signo
constant-the-angle-unit-degrees-4217a906 = la unidad de ángulo grados
constant-the-angle-unit-radians-a8540b39 = la unidad de ángulo radianes
constant-a-reserved-constant-14ee2304 = una constante reservada
plot-a-condition-b2d298c1 = una condición
plot-a-declaration-9f420eb0 = una declaración
plot-a-definition-677c3f0d = una definición
plot-a-matrix-2e5214dd = una matriz
plot-a-relation-ce0040e0 = una relación
plot-a-region-with-or-4c420357 = una región con `or`
plot-a-surface-4ec2155f = una superficie
plot-a-vector-01f2ac83 = un vector
plot-an-inequality-1e34e219 = una inecuación
plot-more-than-100-curves-aa678618 = más de 100 curvas
plot-an-integer-parameter-34cf762b = un parámetro entero
plot-three-or-more-variables-2ffe1324 = tres o más variables
plot-a-system-of-equations-c94750c5 = un sistema de ecuaciones
plot-a-malformed-vector-5d9883f0 = un vector mal formado
plot-a-vector-with-non-numeric-bounds-12075e05 = un vector con límites no numéricos
plot-a-zero-step-6f147510 = un paso cero
plot-a-vector-of-more-than-1000-elements-0721faba = un vector de más de 1000 elementos
plot-an-empty-vector-8afc79b2 = un vector vacío
plot-a-malformed-node-23233d23 = un nodo mal formado
constant-euler-s-number-5659ff6d = el número de Euler
constant-euler-s-constant-bd73abb8 = la constante de Euler
constant-catalan-s-constant-74f1c065 = la constante de Catalan
constant-infinity-43ad5579 = el infinito
constant-undefined-9b61ad43 = indefinido
msg-no-curves = no hay curvas
msg-part-highlighted = el valor de una parte se aplica a la entrada resaltada
msg-edit-no-position = no existe esa posición
msg-edit-no-entry = esa entrada ya no existe
msg-edit-not-comment = esa entrada no es un comentario
msg-edit-no-curve = no existe esa curva en la gráfica
