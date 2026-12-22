//! Picking the API key for CLIs that talk to several providers (OpenCode, omp): the model
//! is given as `provider/model`, and only that provider's key is passed on.

use sasori_core::{CliId, ErrorKind, SasoriError};

use crate::HostEnv;

/// `(provider prefix, variable the CLI reads)`.
pub(crate) type KeyTable = &'static [(&'static str, &'static str)];

/// The provider part of `provider/model`.
fn provider_of(model: &str) -> Option<&str> {
    let (provider, rest) = model.split_once('/')?;
    (!provider.is_empty() && !rest.is_empty()).then_some(provider)
}

/// Finds the key variable for `model` and its value on the host. Never falls back to
/// another provider's key or to a saved login.
pub(crate) fn key_for(
    cli: CliId,
    model: Option<&str>,
    table: KeyTable,
    host: &HostEnv,
) -> Result<(String, String), SasoriError> {
    let providers: Vec<&str> = table.iter().map(|(p, _)| *p).collect();
    let model = model.ok_or_else(|| {
        SasoriError::new(
            ErrorKind::Usage,
            format!(
                "{} needs a model as provider/model ({}) so Sasori knows which API key to pass",
                cli.display_name(),
                providers.join(", ")
            ),
        )
    })?;
    let provider = provider_of(model).ok_or_else(|| {
        SasoriError::new(
            ErrorKind::Usage,
            format!(
                "{}: model {model:?} must be written as provider/model ({})",
                cli.display_name(),
                providers.join(", ")
            ),
        )
    })?;
    let var = table
        .iter()
        .find(|(p, _)| *p == provider)
        .map(|(_, v)| *v)
        .ok_or_else(|| {
            SasoriError::new(
                ErrorKind::Usage,
                format!(
                    "{}: provider {provider:?} is not supported yet; use one of {}",
                    cli.display_name(),
                    providers.join(", ")
                ),
            )
        })?;
    let key = host.non_empty(var).ok_or_else(|| {
        SasoriError::new(
            ErrorKind::AuthMissing,
            format!(
                "{} worker with a {provider} model needs {var}; Sasori never uses a saved login for this CLI",
                cli.display_name()
            ),
        )
    })?;
    Ok((var.to_string(), key.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: KeyTable = &[
        ("anthropic", "ANTHROPIC_API_KEY"),
        ("openai", "OPENAI_API_KEY"),
    ];

    #[test]
    fn picks_only_the_model_providers_key() {
        let host = HostEnv::from_pairs([("ANTHROPIC_API_KEY", "a"), ("OPENAI_API_KEY", "o")]);
        let (var, key) = key_for(CliId::Opencode, Some("openai/gpt-x"), TABLE, &host).expect("key");
        assert_eq!((var.as_str(), key.as_str()), ("OPENAI_API_KEY", "o"));
    }

    #[test]
    fn errors_are_specific() {
        let host = HostEnv::from_pairs([("OPENAI_API_KEY", "o")]);
        let kind = |m: Option<&str>| key_for(CliId::Omp, m, TABLE, &host).unwrap_err().kind;
        assert_eq!(kind(None), ErrorKind::Usage);
        assert_eq!(kind(Some("sonnet")), ErrorKind::Usage);
        assert_eq!(kind(Some("/x")), ErrorKind::Usage);
        assert_eq!(kind(Some("mistral/large")), ErrorKind::Usage);
        assert_eq!(kind(Some("anthropic/sonnet")), ErrorKind::AuthMissing);
    }
}
