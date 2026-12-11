# DwarfStar for Mesh

Run [DwarfStar (ds4)](https://github.com/antirez/ds4) models through Mesh's
OpenAI-compatible API. Apple Silicon and Linux packages bundle the engine,
fetch the model you name, and start and stop the server with Mesh. Windows
x86-64 and ARM64 packages connect to an existing DwarfStar server.

**Early access on Mesh v0.77.0+.** Apple
Silicon uses Metal. Linux packages use the CPU backend for DeepSeek V4 Flash
text inference. V4.1, GLM 5.3, Qwen 3.8 and vision need a GPU backend at the
pinned DwarfStar revision. Models are large (DeepSeek V4 Flash Q2 is ~81 GiB),
so pick one that fits available memory.

## Install

```sh
mesh-llm plugins install Mesh-LLM/ds4-plugin
```

### Bundle on Apple Silicon and Linux

Add this configuration to `~/.mesh-llm/config.toml`.

```toml
[runtime]
mode = "on_demand"   # don't also load a built-in model next to DwarfStar

[[plugin]]
name = "ds4-plugin"
args = ["serve", "--model", "ds4f-q2"]
```

Then run `mesh-llm serve`. The first start downloads the model (progress shows
in the terminal) and later starts reuse it. Once it's loaded, the model appears
in `curl http://127.0.0.1:9337/v1/models`. Use that id in any OpenAI-compatible
client.

### Connect to a running DwarfStar server

On Windows, start `ds4-server` on a supported host where the model is already
available. This can be a Linux instance under WSL 2 that can run the model or a
separate Linux or Apple Silicon machine. Start the server using the upstream
instructions and make its OpenAI-compatible `/v1` endpoint reachable from Mesh.
Use a loopback endpoint for a local instance or a trusted network for a remote
server. The connector does not download weights, start or stop the server, or
manage server authentication.

Add this to the Mesh configuration, substituting the address of the server.
The `attach` command also works with the Apple Silicon and Linux packages.

```toml
[[plugin]]
name = "ds4-plugin"
args = ["attach", "--url", "http://127.0.0.1:8080/v1"]
```

Run `mesh-llm serve` and check `/v1/models` on Mesh's API for the model ID.

## Details

- `--model` takes any name upstream's downloader accepts, e.g. `ds4f-q2`,
  `ds4f-q4`, `ds41f-q2`, `glm53-q2`, `qwen38-q4k`. See
  [ds4 models](https://github.com/antirez/ds4/blob/main/docs/MODELS.md).
  Only `ds4f-q2` has been tested through Mesh so far.
- Already have weights? Use `"--weights", "/path/to/model.gguf"` instead of `--model`.
- Weights are stored in `~/.mesh-llm/models/ds4` (change with `--model-dir`).
  They are kept when you stop, uninstall or upgrade the plugin.
- Context uses ds4-server's default (32768); set `"--context", "65536"` to change.
- An interrupted download resumes on the next start. Some models (PRO, MXFP4)
  need the Hugging Face CLI: `python3 -m pip install -U huggingface_hub hf_xet`.
  `HF_TOKEN` is honoured.
- Config changes take effect when you restart Mesh. Ctrl+C stops the plugin and
  its bundled engine in `serve` mode.
- Mesh routes to DwarfStar as one local endpoint; it does not split the model
  across Mesh nodes.

## Development

`just build`, `just verify`, `just clean`. Default tests use fake backends and a
fake downloader, never real weights. `just acceptance http://127.0.0.1:9337/v1`
probes an already running instance. Maintainers package with
`just package-macos /path/to/clean/pinned/ds4` or
`just package-linux /path/to/clean/pinned/ds4` on the target platform
(upstream revision `0aaea5a238fb41a35106a551e73c8409dfb751ac`). These archives
include `ds4-server`, the upstream `download_model.sh` and its license.
The macOS package also carries the Metal assets. Windows archives contain
the connector executable and plugin manifest.

Releases: see [RELEASING.md](RELEASING.md).

The same guidance is published as a browsable site in
[docs-site](docs-site/). Run `npm run dev` inside that directory to preview it
locally and `npm run build` to produce the static output.
