# Environment variables

| Variable | Used by | Meaning |
|----------|---------|---------|
| `DOCKER_HOST` | the default runner (unset or `docker`) | The endpoint the Docker CLI convention defines; unset means the local Docker socket |
| `NCBUILD_STORE` | store resolution | Store root, overriding the default; beaten by `--store` (see [store](store.md)) |
| `XDG_CACHE_HOME` | store default | Base of the default store root (`$XDG_CACHE_HOME/ncbuild`); must be absolute, otherwise ignored |
| `HOME` | store default, named runners | Fallback store base (`$HOME/.cache/ncbuild`); socket location for `orbstack` and `colima` runners |
| `XDG_RUNTIME_DIR` | the `podman` runner | Socket directory (`$XDG_RUNTIME_DIR/podman/podman.sock`) |
| `RUST_LOG` | logging | Log filter, as `env_logger` defines it; the default is `info`, or `debug` with `--debug` |

Empty values are treated as unset for `NCBUILD_STORE`, `XDG_CACHE_HOME`,
`HOME` and `XDG_RUNTIME_DIR`.
