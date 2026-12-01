# Operator

Operator is an external MeshLLM plugin for managing a mesh. The initial
dashboard shows the local node state, the number of connected peers, and the
models available across the mesh.

## Build and install

Build and validate locally with `just build` and `just check`. Package the
binary, runtime-generated manifest, and browser bundle for the Mesh installer:

```sh
mkdir -p target/package/operator
cp target/debug/mesh-operator target/package/operator/operator
cp plugin.toml target/package/operator/
cp -R bundle target/package/operator/
target/debug/mesh-operator --print-package-manifest > target/package/operator/plugin-manifest.json
tar -czf target/operator-local.tar.gz -C target/package operator
mesh-llm plugins install --archive target/operator-local.tar.gz --name operator
```

On Windows, copy the binary as `operator.exe` and create a ZIP archive. Start MeshLLM
and open **Operator** in the console. You can promote it to a primary tab in
Configuration → Plugins.

## Release

A `v*` tag builds archives for Linux x86-64 and ARM64, macOS ARM64, and
Windows x86-64 and ARM64. All archives carry the plugin manifest and dashboard
bundle. Build and release scaffolding comes from the
[MeshLLM example plugin](https://github.com/Mesh-LLM/example-plugin).
