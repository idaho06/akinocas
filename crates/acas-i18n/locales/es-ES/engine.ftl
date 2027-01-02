### Spanish: the engine's notes, warnings and errors.

msg-engine-unsupported = no admitido: { $detail }
msg-engine-math = error matemático: { $detail }
msg-engine-too-large = resultado demasiado grande: { $detail }
msg-engine-timeout = se ha agotado el tiempo
msg-engine-cancelled = cancelado
msg-engine-integrand-not-real = el integrando no es real en parte del intervalo
msg-engine-internal = error interno del motor: { $detail }
msg-engine-expansion = la expansión ha recorrido más de { $max } nodos
msg-engine-recursive = definición recursiva de { $name }
msg-engine-a-matrix-shape = una matriz { $shape }
msg-engine-a-vector-shape = un { $shape }
msg-engine-add-number-matrix = no se pueden sumar una matriz y un número
msg-engine-add-number-vector = no se pueden sumar un vector y un número
msg-engine-add-shapes = no se puede sumar { $left } y { $right }
msg-engine-assumption = no se puede leer la declaración `{ $text }`
msg-engine-nests = el resultado tiene demasiados niveles de anidamiento
msg-engine-result-chars = { $count ->
    [one] el resultado tiene { $count } carácter
   *[other] el resultado tiene { $count } caracteres
}
msg-engine-request-chars = { $count ->
    [one] la petición tiene { $count } carácter
   *[other] la petición tiene { $count } caracteres
}
msg-engine-partial = resultado parcial
msg-engine-time-limit = se ha alcanzado el límite de tiempo
msg-engine-count = { $count ->
    [one] el motor ha dado { $count } resultado para una subexpresión
   *[other] el motor ha dado { $count } resultados para una subexpresión
}
msg-engine-unbounded = `±∞` (`zoo`) no está acotado y no tiene signo, como en 1/0
msg-engine-undefined = `?` (`nan`) no está definido, como en 0/0
msg-engine-breakpoint = no se ha comprobado la derivabilidad en { $var } = { $point }
msg-engine-breakpoints = no se ha comprobado la derivabilidad en los puntos de cambio
msg-engine-charpoly-occurs = charpoly: { $name } ya aparece en la matriz; indica otra variable con charpoly(M, x)
msg-engine-charpoly-variable = charpoly: el segundo argumento debe ser una variable
msg-engine-check-infinite = los dos lados son infinitos
msg-engine-check-order = Comprobar no puede ordenar vectores ni matrices
msg-engine-check-relation = Comprobar necesita una relación
msg-engine-check-undefined = no definido
msg-engine-choose-variable = elige una variable
msg-engine-complex-only = solo se muestran las soluciones principales
msg-engine-corners = hay más de { $max } posibles puntos de esquina
msg-engine-count-whole = `{ $name }` necesita un número entero no negativo como cantidad
msg-engine-cross = cross: requiere dos vectores de 3 elementos; las longitudes son { $first } y { $second }
msg-engine-declare-positive-integer = para obtener una fórmula, declara { $name } :∈ Integer (0, inf)
msg-engine-declared-domains = los dominios declarados
msg-engine-declarations-contradict = las declaraciones de { $name } se contradicen entre sí
msg-engine-definition-target = una definición no puede ser el objeto de un comando
msg-engine-depends = depende de { $names }
msg-engine-depends-on-signs = las soluciones dependen de los valores de { $names }; declarar sus signos, como { $first } > 0, puede permitir resolverla
msg-engine-depends-true-where = depende de { $name }: se cumple donde { $condition }
msg-engine-diff = Diff: { $detail }
msg-engine-diff-cap = orden de derivación mayor que { $max }
msg-engine-diff-integer = Diff: el orden de derivación debe ser un entero, no { $got }
msg-engine-diff-negative = Diff: el orden de derivación { $n } es negativo
msg-engine-digits-unreachable = no se pueden alcanzar los dígitos pedidos
msg-engine-diverges = la integral diverge
msg-engine-diverges-at = la integral diverge en { $name } = { $points }
msg-engine-diverges-factor = { $warning } si el factor constante no es cero
msg-engine-element = { $name }: elemento { $index }: { $detail }
msg-engine-eigen-roots = los valores exactos son raíces de un polinomio; Aproximar los da como números
msg-engine-eigenvalues-missing = no se pueden hallar todos los autovalores
msg-engine-equation-domain = el dominio de la ecuación
msg-engine-every-point = todos los puntos entre ellos son óptimos
msg-engine-face-unbounded = la cara óptima no está acotada; hay otros puntos óptimos
msg-engine-fallback = Integral calculada como F(b) - F(a) sin comprobar si hay singularidades entre los límites; declara los símbolos (p. ej., a positivo) para obtener un resultado comprobado
msg-engine-free-symbol = no hay valor numérico mientras { $name } sea libre
msg-engine-general = { $call } vale para { $parameters } en general; los valores especiales pueden diferir
msg-engine-general-check = { $call } vale para { $parameters } en general; revisa { $checks } por separado
msg-engine-general-where = { $call } vale para { $parameters } en general; solo puede diferir donde { $conditions }
msg-engine-grows-too-large = el cálculo crece demasiado
msg-engine-held-list = la ecuación contiene un vector o una matriz que no se puede evaluar
msg-engine-holds-where = solo vale donde { $conditions }
msg-engine-holds-where-defined = solo vale donde ambos lados están definidos
msg-engine-inf-minus-inf = { $warning } (inf - inf)
msg-engine-infinite-value = el valor es infinito
msg-engine-integers = los enteros
msg-engine-integers-with = los enteros con { $range }
msg-engine-interval-many = hay más de { $max } soluciones en este intervalo; da uno más corto
msg-engine-interval-unknown = no se conocen las soluciones en este intervalo
msg-engine-inverse-not-square = solo una matriz cuadrada tiene inversa; esta es { $shape }
msg-engine-inverse-vector = solo una matriz cuadrada tiene inversa, no un { $shape }
msg-engine-iterates-no-repeat = iterates: ningún término se repite en { $max } términos; da una cantidad, como en iterates(f, x, x0, n)
msg-engine-kind-list = una lista
msg-engine-kind-matrix = una matriz
msg-engine-limits-finite = los límites deben ser finitos
msg-engine-limits-order = el límite inferior está por encima del superior
msg-engine-limits-real = los límites deben ser números reales
msg-engine-linear = con varias incógnitas solo se pueden resolver inecuaciones lineales con coeficientes racionales; «Añadir a la gráfica» dibuja la región
msg-engine-matrix-2x2 = { $name }: requiere una matriz de al menos 2×2
msg-engine-matrix-here = aquí no se puede usar una matriz
msg-engine-matrix-scalar = no se puede resolver una ecuación matricial contra un escalar
msg-engine-matrix-shapes = los lados de la ecuación matricial tienen formas distintas ({ $left } y { $right })
msg-engine-matrix-too-long = la matriz exacta es demasiado larga para leerla; Aproximar da sus números
msg-engine-matrix-too-long-names = la matriz exacta es demasiado larga para leerla
msg-engine-multiply-shapes = no se puede multiplicar { $left } por { $right }
msg-engine-name-unknowns = indica las incógnitas: el sistema tiene más variables que ecuaciones (usa vars)
msg-engine-ne = todavía no se puede resolver ≠
msg-engine-needs-number = `{ $name }` necesita un número, no { $kind }
msg-engine-no-answer = no se ha encontrado respuesta
msg-engine-no-corner = la región no tiene ningún punto de esquina
msg-engine-no-maximum = el objetivo no tiene máximo en la región; incógnitas: { $names }
msg-engine-no-logarithm = no se ha encontrado un logaritmo de esta matriz
msg-engine-no-exponential = no se ha encontrado una exponencial de esta matriz
msg-engine-no-method = todavía no hay método para esto
msg-engine-no-minimum = el objetivo no tiene mínimo en la región; incógnitas: { $names }
msg-engine-no-solution = no hay solución
msg-engine-no-solutions = No se han encontrado soluciones
msg-engine-no-square-root = no se ha encontrado una raíz cuadrada de esta matriz
msg-engine-no-unknown = { $name }: el objetivo y las restricciones no nombran ninguna incógnita
msg-engine-not-attained = el óptimo no se alcanza (el borde es estricto)
msg-engine-not-diagonalizable = la matriz no es diagonalizable
msg-engine-not-matrix = no es una matriz: todas las filas deben ser listas de la misma longitud, con números o expresiones
msg-engine-not-occur = { $unknown } no aparece en la ecuación
msg-engine-number-too-large = número demasiado grande: la potencia de diez está limitada a ±{ $max }
msg-engine-objective-linear = { $name }: el objetivo debe ser lineal en las incógnitas y con coeficientes racionales
msg-engine-one-equation = la resolución general admite una sola ecuación; usa Resolver
msg-engine-or-constraint = no se puede usar `or` en las restricciones de maximize o minimize
msg-engine-or-one-unknown = solve admite `or` solo con una incógnita
msg-engine-periodic = ecuación periódica: solo se muestran sus soluciones principales; prueba Resolución general
msg-engine-pole = el integrando no está definido en { $var_name } = { $points }, dentro del intervalo
msg-engine-power-of-ten = el resultado necesita una potencia de diez mayor que ±{ $max }
msg-engine-power-square = una potencia necesita una matriz cuadrada, no { $shape }
msg-engine-principal-only = ecuación periódica: solo se muestran sus soluciones principales; Resolución general en un intervalo muestra las demás soluciones reales
msg-engine-real-root = la raíz real es { $text }: usa Simplificar con la rama «Real»
msg-engine-reals = los números reales
msg-engine-region-bounded = puntos de esquina de la región, acotada
msg-engine-region-outside = no pertenecen a la región: { $points }
msg-engine-region-superfluous = sobran: { $items }
msg-engine-region-unbounded = puntos de esquina de la región, no acotada
msg-engine-reserved-variable = `{ $name }` es { $meaning } y no puede ser la variable de una operación de cálculo ni de un generador de listas
msg-engine-root-index = el índice de raíz { $index } está fuera de rango
msg-engine-several-integer = no se puede resolver con varias incógnitas si { $name } se declara entera
msg-engine-shape-vector = vector de { $length }
msg-engine-singular = la matriz es singular
msg-engine-singular-inverse = la matriz es singular, así que no tiene inversa
msg-engine-singular-log = la matriz es singular, así que no tiene logaritmo
msg-engine-square-shape = { $op }: requiere una matriz cuadrada, no una de { $nrows }×{ $ncols }
msg-engine-square-vector = { $op }: requiere una matriz cuadrada, no un vector
msg-engine-squarefree-variable = la factorización libre de cuadrados necesita una sola variable
msg-engine-system-inequality = todavía no se pueden resolver sistemas con inecuaciones
msg-engine-system-infinite = este sistema tiene infinitas soluciones, que no se pueden enumerar
msg-engine-system-infinite-name = este sistema tiene infinitas soluciones, que no se pueden enumerar; indica las incógnitas (usa vars) para que los demás nombres cuenten como parámetros
msg-engine-system-large = este sistema es demasiado grande
msg-engine-system-shape = no se puede resolver este sistema: no es lineal ni un sistema polinómico de los que se admiten
msg-engine-system-unsolved = no se puede resolver este sistema
msg-engine-takes-number = `{ $name }` admite un número, no { $kind }
msg-engine-taylor-integer = Taylor: el grado debe ser un entero, no { $got }
msg-engine-this-diverges = esto diverge
msg-engine-tree-chain = el motor no admite relaciones encadenadas
msg-engine-tree-declaration = el motor no admite declaraciones
msg-engine-tree-definition = el motor no admite definiciones
msg-engine-tree-opaque = el motor no admite el nodo opaco { $name }
msg-engine-unchecked = no se han podido comprobar todas las soluciones contra { $outside }
msg-engine-undecided = no se ha podido decidir
msg-engine-undecided-general = no se ha podido decidir: el valor de { $call } es el de { $parameter } en general
msg-engine-unknown-inside = no se puede despejar { $unknown } dentro de { $call }: su valor es el de { $unknown } en general
msg-engine-unreliable-integral = no se puede obtener un valor numérico fiable para esta integral; prueba a reescribir el integrando
msg-engine-unsolved = no se ha podido resolver; se muestra sin resolver, lo que no significa que no haya soluciones
msg-engine-use-identity = usa { $scalar }*identity_matrix({ $n })
msg-engine-use-norm = la longitud de un vector es `norm`
msg-engine-vector-equation-lengths = los lados de la ecuación vectorial tienen longitudes distintas ({ $left } y { $right })
msg-engine-vector-equation-scalar = no se puede resolver una ecuación vectorial contra un escalar
msg-engine-vector-here = aquí no se puede usar un vector
msg-engine-vector-relation-lengths = los lados de la relación vectorial tienen longitudes distintas ({ $left } y { $right })
msg-engine-vector-relation-scalar = no se puede resolver una relación vectorial contra un escalar
msg-engine-vector-step = vector: el paso es cero, así que el rango no termina
msg-engine-none-with = { $count ->
    [one] No hay soluciones con { $outside } ({ $count } descartada)
   *[other] No hay soluciones con { $outside } ({ $count } descartadas)
}
msg-engine-none-in = { $count ->
    [one] No hay soluciones en { $outside } ({ $count } descartada)
   *[other] No hay soluciones en { $outside } ({ $count } descartadas)
}
msg-engine-none-principal-with = { $count ->
    [one] No hay soluciones principales con { $outside } ({ $count } descartada)
   *[other] No hay soluciones principales con { $outside } ({ $count } descartadas)
}
msg-engine-none-principal-in = { $count ->
    [one] No hay soluciones principales en { $outside } ({ $count } descartada)
   *[other] No hay soluciones principales en { $outside } ({ $count } descartadas)
}
msg-engine-none-undefined = { $count ->
    [one] No se han encontrado soluciones ({ $count } descartada donde la ecuación no está definida)
   *[other] No se han encontrado soluciones ({ $count } descartadas donde la ecuación no está definida)
}
msg-engine-left-out-undefined = { $count ->
    [one] { $count } solución descartada donde la ecuación no está definida
   *[other] { $count } soluciones descartadas donde la ecuación no está definida
}
msg-engine-none-not-real = { $count ->
    [one] No se han encontrado soluciones ({ $count } descartada donde la ecuación no es real)
   *[other] No se han encontrado soluciones ({ $count } descartadas donde la ecuación no es real)
}
msg-engine-left-out-not-real = { $count ->
    [one] { $count } solución descartada donde la ecuación no es real
   *[other] { $count } soluciones descartadas donde la ecuación no es real
}
msg-engine-left-out-outside = { $count ->
    [one] { $count } solución fuera de { $outside } descartada
   *[other] { $count } soluciones fuera de { $outside } descartadas
}
msg-engine-too-many-elements = { $name }: más de { $max } elementos
msg-engine-too-many-steps = { $name }: más de { $max } pasos
