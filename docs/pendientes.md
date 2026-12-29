# Pendientes de Shortcnt

## Mejorar la nitidez del texto del instalador de Windows

Conservar el diseño aprobado de Ocaso y comparar el instalador con la primera pantalla del simulador HTML de primer inicio.

- [ ] Migrar el dibujo de texto de GDI a DirectWrite en [paint.rs](../installer/src/paint.rs) y revisar la carga de las fuentes integradas en [fonts.rs](../installer/src/fonts.rs).
- [ ] Usar posicionamiento subpíxel para mejorar la definición del texto pequeño.
- [ ] Igualar los pesos del HTML con Geist Regular (400) para el título, el selector y la descripción, Geist Medium (500) para el botón principal y Geist Mono Regular (400) para la versión.
- [ ] Comparar capturas en Windows al 100 %, 125 % y 150 % de escala. Verificar la nitidez, la alineación y que el texto quepa en español e inglés.
