# Moonrise

```
cargo xtask build              # wasm + web + go server
cargo xtask dev                # build and run server on 127.0.0.1:8080 (-dev)
cargo xtask pages              # static demo build in target/pages
cargo xtask check              # fmt, clippy, tests, go vet, go test
npx wrangler deploy            # publish target/pages
```

```
crates/ascii        intro scene, timeline and grid (pure rust)
crates/intro-web    wasm bundle: intro renderer, feed, charts
crates/chart, data, grid
apps/desktop        tauri shell, loads the same web build
apps/web/www        html, css and the js glue
server              go api, stream, auth, model gateway
xtask               the build script
```
