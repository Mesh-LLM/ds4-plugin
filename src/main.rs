#[cfg(unix)]
mod serving;

use anyhow::{Context, Result, ensure};
#[cfg(unix)]
use clap::Args as ClapArgs;
use clap::{Parser, Subcommand};
use mesh_llm_plugin::{PluginMetadata, PluginRuntime, PluginStartupPolicy, plugin_server_info};
#[cfg(unix)]
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about = "DwarfStar inference plugin for Mesh")]
struct Args {
    #[command(subcommand)]
    command: Commands,
}

#[derive(ClapArgs)]
#[group(required = true, multiple = false)]
#[cfg(unix)]
struct Source {
    /// ds4 model name (as accepted by upstream download_model.sh, e.g. ds4f-q2,
    /// ds41f-q2, glm53-q2, qwen38-q4k). Downloaded on first start if missing.
    #[arg(long)]
    model: Option<String>,
    /// Existing GGUF weight file to serve instead of a named model.
    #[arg(long)]
    weights: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Commands {
    #[command(hide = true)]
    #[cfg(unix)]
    WatchBackend {
        runtime: PathBuf,
        weights: PathBuf,
        context: u32,
        port: u16,
        parent: u32,
    },
    /// Run as a Mesh plugin: fetch the model if needed, then serve it.
    #[cfg(unix)]
    Serve {
        #[command(flatten)]
        source: Source,
        /// Where named models are stored (default ~/.mesh-llm/models/ds4).
        #[arg(long)]
        model_dir: Option<PathBuf>,
        /// Context size passed to ds4-server; omit to use its default.
        #[arg(long)]
        context: Option<u32>,
        #[arg(long, hide = true)]
        runtime: Option<PathBuf>,
        /// Run a direct loopback trial without Mesh (HTTP port printed on stderr).
        #[arg(long)]
        standalone: bool,
    },
    /// Connect Mesh to a running DwarfStar server.
    Attach {
        /// OpenAI-compatible base URL (for example, http://localhost:8080/v1).
        #[arg(long)]
        url: String,
    },
}

fn plugin_name() -> Result<&'static str> {
    let executable = std::env::current_exe()?;
    Ok(
        if executable.file_stem().and_then(|stem| stem.to_str()) == Some("ds4-plugin") {
            "ds4-plugin"
        } else {
            "ds4"
        },
    )
}

fn plugin(name: &str, url: String, managed: bool) -> mesh_llm_plugin::SimplePlugin {
    let (description, endpoint) = if managed {
        (
            "Managed local DwarfStar inference",
            mesh_llm_plugin::inference::provider("ds4", url),
        )
    } else {
        (
            "Connect to a running DwarfStar inference server",
            mesh_llm_plugin::inference::openai_http("ds4", url),
        )
    };
    mesh_llm_plugin::plugin! {
        metadata: PluginMetadata::new(name, env!("CARGO_PKG_VERSION"), plugin_server_info(
            name, env!("CARGO_PKG_VERSION"), "DwarfStar", description, None::<String>)),
        startup_policy: PluginStartupPolicy::Any,
        inference: [endpoint],
    }
    .on_initialize(|request, _| {
        Box::pin(async move {
            if request.host_protocol_version != mesh_llm_plugin::PROTOCOL_VERSION {
                return Err(mesh_llm_plugin::PluginError::internal(format!(
                    "incompatible Mesh plugin protocol: host={}, plugin={}",
                    request.host_protocol_version,
                    mesh_llm_plugin::PROTOCOL_VERSION
                )));
            }
            Ok(())
        })
    })
}

fn attach_url(value: &str) -> Result<String> {
    let url = url::Url::parse(value.trim()).context("parse DwarfStar endpoint URL")?;
    ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "DwarfStar endpoint must be an HTTP(S) URL without credentials, query, or fragment"
    );
    let address = url.as_str().trim_end_matches('/');
    ensure!(
        url.path().trim_end_matches('/').ends_with("/v1"),
        "DwarfStar endpoint path must end in /v1"
    );
    Ok(address.to_owned())
}

#[tokio::main]
async fn main() -> Result<()> {
    match Args::parse().command {
        Commands::Attach { url } => {
            ensure!(
                std::env::var_os("MESH_LLM_PLUGIN_ENDPOINT").is_some(),
                "attach must be launched by Mesh as a plugin"
            );
            PluginRuntime::run(plugin(plugin_name()?, attach_url(&url)?, false)).await
        }
        #[cfg(unix)]
        Commands::WatchBackend {
            runtime,
            weights,
            context,
            port,
            parent,
        } => serving::watch_backend(runtime, weights, context, port, parent).await,
        #[cfg(unix)]
        Commands::Serve {
            source,
            model_dir,
            context,
            runtime,
            standalone,
        } => {
            let runtime = runtime.unwrap_or(
                std::env::current_exe()?
                    .parent()
                    .expect("executable parent")
                    .join("runtime"),
            );
            let weights = match (source.model, source.weights) {
                (Some(model), _) => serving::Weights::Model(model),
                (None, Some(path)) => serving::Weights::Path(path),
                (None, None) => unreachable!("clap requires --model or --weights"),
            };
            anyhow::ensure!(context != Some(0), "--context must be positive");
            serving::run(
                runtime,
                weights,
                model_dir,
                context.unwrap_or(0),
                standalone,
            )
            .await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn serve_needs_exactly_one_source() {
        assert!(Args::try_parse_from(["ds4"]).is_err());
        assert!(Args::try_parse_from(["ds4", "serve"]).is_err());
        assert!(
            Args::try_parse_from(["ds4", "serve", "--model", "ds4f-q2", "--weights", "/m"])
                .is_err()
        );
        assert!(Args::try_parse_from(["ds4", "serve", "--model", "glm53-q2"]).is_ok());
        assert!(
            Args::try_parse_from(["ds4", "serve", "--weights", "/m", "--context", "100000"])
                .is_ok()
        );
    }

    #[test]
    fn attach_validates_the_openai_base_url() {
        assert_eq!(
            attach_url("https://ds4.example/proxy/v1/").unwrap(),
            "https://ds4.example/proxy/v1"
        );
        for address in [
            "ftp://host/v1",
            "http://user:secret@host/v1",
            "http://host/v1?token=secret",
            "http://host/v1#fragment",
            "http://host/v1/models",
        ] {
            assert!(attach_url(address).is_err(), "accepted {address}");
        }
    }
}
