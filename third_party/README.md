# third_party

## esp-idf-svc

Crates.io **0.52.1** plus a one-file change: `src/ws/client.rs` handles
`WEBSOCKET_EVENT_BEGIN` / `WEBSOCKET_EVENT_FINISH` (Espressif websocket component on IDF 5.4+).

Without this, WSS logs `ESP_ERR_INVALID_ARG` and disconnects before Hello.

Remove this directory and the root `[patch.crates-io]` entry when a newer **esp-idf-svc** includes the same match arms.

## esp-idf-sys

Patched locally for ESP-IDF 6.0 + ESP32-P4 integration, including:
- IDF 6 headers (`freertos/freertos_debug.h`, `mbedtls/private/sha256.h`, `driver/uart_vfs.h`, `soc/gpio_reg.h`), opaque `pcnt_unit_t`, and Clang GCC-sysroot discovery.
- Idempotent `ENCODING UTF-8` fix for ESP-IDF 6.0 `tools/cmake/toolchain_flags.cmake` so non-ASCII workspace paths do not corrupt `-specs=.../picolibc.specs` response files.
