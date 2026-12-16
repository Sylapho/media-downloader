use crate::{
    dependencies::{check_tool, ErrorCode, ExecutableResolver, Tool},
    extractor::{ExtractionError, ExtractionErrorCode},
    process::ProcessRunner,
};

#[cfg(test)]
mod tests;

pub(crate) struct RuntimeSelection {
    pub argument: Option<String>,
    pub unavailable_code: ExtractionErrorCode,
}

/// Resolve and probe through the same restricted policy as the media tools.
/// No implicit yt-dlp runtime search (including its current-directory search).
pub(crate) async fn select_runtime(
    runner: &impl ProcessRunner,
    resolver: &impl ExecutableResolver,
) -> Result<RuntimeSelection, ExtractionError> {
    let (deno, node) = tokio::join!(
        check_tool(Tool::Deno, runner, resolver),
        check_tool(Tool::Node, runner, resolver),
    );
    for status in [&deno, &node] {
        let code = status.error.as_ref().map(|error| &error.code);
        if code == Some(&ErrorCode::InvalidConfiguration)
            || (resolver.is_configured(status.tool)
                && !status.available
                && code != Some(&ErrorCode::UnsupportedVersion))
        {
            return Err(runtime_configuration_error());
        }
    }
    // Match yt-dlp's preference; an absent/old automatic Deno can fall back to Node.
    for status in [&deno, &node] {
        if status.available {
            let path = resolver
                .resolve(status.tool)
                .map_err(|_| runtime_configuration_error())?;
            let path = path
                .to_str()
                .filter(|_| path.is_absolute())
                .ok_or_else(runtime_configuration_error)?;
            return Ok(RuntimeSelection {
                argument: Some(format!("{}:{path}", status.tool.name())),
                unavailable_code: ExtractionErrorCode::RuntimeRequired,
            });
        }
    }
    let unsupported = [&deno, &node].iter().any(|status| {
        status
            .error
            .as_ref()
            .is_some_and(|error| error.code != ErrorCode::NotFound)
    });
    Ok(RuntimeSelection {
        argument: None,
        unavailable_code: if unsupported {
            ExtractionErrorCode::RuntimeUnsupported
        } else {
            ExtractionErrorCode::RuntimeRequired
        },
    })
}

fn runtime_configuration_error() -> ExtractionError {
    ExtractionError::new(ExtractionErrorCode::RuntimeInvalidConfiguration,
        "Fix MEDIA_DOWNLOADER_DENO_PATH / MEDIA_DOWNLOADER_NODE_PATH: use an absolute native executable file path (not a directory, quoted value or shell script). Check file access or remove the override, then restart the app.")
}
