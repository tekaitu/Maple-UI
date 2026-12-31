#ifndef MAPLE_COSMETIC_RUNTIME_H
#define MAPLE_COSMETIC_RUNTIME_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Returns the ABI major version. Hosts must check this before calling the parser. */
uint32_t maple_ui_cosmetic_runtime_abi_version(void);

/*
 * Parses a Maple cosmetic package, maple-model-v1 JSON and its PNG atlas through Maple-UI.
 * The returned UTF-8 JSON is owned by Maple-UI and must be released with the function below.
 * A non-null result with ok=false contains a validation error. Null means an invalid call or panic.
 */
char *maple_ui_cosmetic_runtime_interpret(const uint8_t *package, size_t package_len,
                                          const uint8_t *model, size_t model_len,
                                          const uint8_t *texture, size_t texture_len);
void maple_ui_cosmetic_runtime_free(char *value);

#ifdef __cplusplus
}
#endif

#endif
