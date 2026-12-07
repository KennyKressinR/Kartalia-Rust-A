# Kartalia · Rust nativo para Android

Stack: **Rust + egui/eframe (OpenGL ES) sobre NativeActivity**, empaquetado con **cargo-apk** en GitHub Actions.
Sin HTML, WebView ni Chromium. Fuentes con tildes y emojis incluidas.

## Archivos (todo en la RAÍZ del repo, salvo el workflow)

```
.github/workflows/build.yml   workflow que compila, firma, verifica y publica el APK
Cargo.toml  Cargo.lock        dependencias fijadas + permisos de Android (INTERNET)
lib.rs                        entrada (y android_main)
cards.rs                      DOMINIO: habilidades, pasivas, elementos, balance PC
game.rs                       DOMINIO: motor de combate determinista (turnos, PA, dados, daño, muertes)
ai.rs                         IA (5 dificultades)
net.rs                        MULTIJUGADOR: descubrimiento UDP + TCP + protocolo + huella de sincronía
lan_ui.rs                     pantalla de sala (crear / buscar / conectar por IP)
battle_ui.rs                  pantalla de batalla (solitario y en red)
ui.rs                         pantallas, editor, teclado en pantalla, ajustes
store.rs                      guardado en archivo de texto
version.txt                   solo el número (1.1, 1.2…)
kartalia.keystore             llave de firma fija (se puede actualizar encima sin desinstalar)
icon.png                      icono (tres cartas amarillas con espada)
```

## Subir (Codespace)
```bash
unzip -o kartalia-rust.zip && rm kartalia-rust.zip
git add -A && git commit -m "Multijugador en red y arreglos de batalla" && git push
```
El APK sale en **Releases** (`Kartalia_v1.1.apk`) y como artefacto de Actions.

## Multijugador (mismo Wi-Fi o punto de acceso de un teléfono)
1. Los dos abren **Multijugador (Wi-Fi)**. Cada uno usa su mazo de «Contra la IA» (mín. 3 cartas).
2. Uno toca **Crear sala**. El otro toca **Buscar salas cercanas** y elige la sala.
3. Si no aparece (algunas redes bloquean el broadcast): el anfitrión ve su IP en pantalla y el otro usa **Conectar por IP**.
4. Los dos teléfonos juegan el mismo combate: solo viajan las acciones y cada una lleva la huella del estado; si algo no coincide, avisa en vez de seguir roto.

Los dos deben tener la misma versión de la app. El anfitrión pone las reglas (PA, comodines…).

## Pruebas (26, en Linux)
Reglas, IA en las 5 dificultades, guardado, y 8 partidas completas entre dos pantallas conectadas por TCP real sin desincronizarse.
