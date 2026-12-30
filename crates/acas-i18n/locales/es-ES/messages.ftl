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
