//! Command-line flags and token loading for the `hexkit-mcp` binary.

use std::net::{IpAddr, Ipv4Addr};

pub const USAGE: &str = "\
Usage:
  hexkit-mcp                              MCP over stdin/stdout (default)
  hexkit-mcp --http <port> [--bind <ip>]  MCP over Streamable HTTP at /mcp

Options:
  --http <port>   Serve HTTP on this port instead of stdio
  --bind <ip>     Address to bind in HTTP mode (default 127.0.0.1; use 0.0.0.0
                  in a container)
  -h, --help      Show this help

HTTP mode requires a bearer token, read from the environment only:
  HEXKIT_MCP_TOKEN        the token itself
  HEXKIT_MCP_TOKEN_FILE   path to a file holding the token (surrounding
                          whitespace is trimmed)
Set exactly one. Clients send `Authorization: Bearer <token>`.";

#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    Stdio,
    Http { bind: IpAddr, port: u16 },
    Help,
}

pub fn parse_args(args: &[String]) -> Result<Mode, String> {
    let mut port = None;
    let mut bind = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Mode::Help),
            "--http" => {
                let value = iter.next().ok_or("--http needs a port")?;
                port = Some(
                    value
                        .parse::<u16>()
                        .map_err(|_| format!("invalid port: {value}"))?,
                );
            }
            "--bind" => {
                let value = iter.next().ok_or("--bind needs an IP address")?;
                bind = Some(
                    value
                        .parse::<IpAddr>()
                        .map_err(|_| format!("invalid bind address: {value}"))?,
                );
            }
            // Tokens on the command line are visible to anyone running `ps`.
            "--token" => {
                return Err(
                    "pass the token via HEXKIT_MCP_TOKEN or HEXKIT_MCP_TOKEN_FILE, not argv".into(),
                )
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    match (port, bind) {
        (None, None) => Ok(Mode::Stdio),
        (None, Some(_)) => Err("--bind only applies with --http <port>".into()),
        (Some(port), bind) => Ok(Mode::Http {
            bind: bind.unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            port,
        }),
    }
}

/// Read the HTTP bearer token from `HEXKIT_MCP_TOKEN` or the file named by
/// `HEXKIT_MCP_TOKEN_FILE`. `env` is injected so tests don't touch the real
/// process environment.
pub fn load_token(env: impl Fn(&str) -> Option<String>) -> Result<String, String> {
    let token = match (env("HEXKIT_MCP_TOKEN"), env("HEXKIT_MCP_TOKEN_FILE")) {
        (Some(_), Some(_)) => {
            return Err("set only one of HEXKIT_MCP_TOKEN and HEXKIT_MCP_TOKEN_FILE".into())
        }
        (Some(token), None) => token,
        (None, Some(path)) => std::fs::read_to_string(&path)
            .map_err(|e| format!("could not read HEXKIT_MCP_TOKEN_FILE ({path}): {e}"))?,
        (None, None) => {
            return Err(
                "HTTP mode needs a bearer token: set HEXKIT_MCP_TOKEN or HEXKIT_MCP_TOKEN_FILE"
                    .into(),
            )
        }
    };

    let token = token.trim();
    if token.is_empty() {
        return Err("the bearer token is empty".into());
    }
    Ok(token.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn env(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |name| map.get(name).cloned()
    }

    #[test]
    fn no_args_is_stdio() {
        assert_eq!(parse_args(&[]), Ok(Mode::Stdio));
    }

    #[test]
    fn http_defaults_to_loopback() {
        assert_eq!(
            parse_args(&args(&["--http", "8765"])),
            Ok(Mode::Http {
                bind: "127.0.0.1".parse().unwrap(),
                port: 8765
            })
        );
    }

    #[test]
    fn bind_overrides_address_in_either_order() {
        let expected = Ok(Mode::Http {
            bind: "0.0.0.0".parse().unwrap(),
            port: 8765,
        });
        assert_eq!(
            parse_args(&args(&["--http", "8765", "--bind", "0.0.0.0"])),
            expected
        );
        assert_eq!(
            parse_args(&args(&["--bind", "0.0.0.0", "--http", "8765"])),
            expected
        );
    }

    #[test]
    fn help_flag() {
        assert_eq!(parse_args(&args(&["--help"])), Ok(Mode::Help));
        assert_eq!(parse_args(&args(&["-h"])), Ok(Mode::Help));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_args(&args(&["--http"])).is_err());
        assert!(parse_args(&args(&["--http", "abc"])).is_err());
        assert!(parse_args(&args(&["--http", "70000"])).is_err());
        assert!(parse_args(&args(&["--http", "1", "--bind", "nas.lan"])).is_err());
        assert!(parse_args(&args(&["--bind", "0.0.0.0"])).is_err());
        assert!(parse_args(&args(&["--port", "1"])).is_err());
    }

    #[test]
    fn refuses_token_on_command_line() {
        let err = parse_args(&args(&["--http", "1", "--token", "x"])).unwrap_err();
        assert!(err.contains("HEXKIT_MCP_TOKEN"), "{err}");
    }

    #[test]
    fn token_from_env() {
        assert_eq!(
            load_token(env(&[("HEXKIT_MCP_TOKEN", " abc \n")])),
            Ok("abc".into())
        );
    }

    #[test]
    fn token_from_file() {
        let path = std::env::temp_dir().join(format!("hexkit-mcp-token-{}", std::process::id()));
        std::fs::write(&path, "from-file\n").unwrap();
        let result = load_token(env(&[("HEXKIT_MCP_TOKEN_FILE", path.to_str().unwrap())]));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(result, Ok("from-file".into()));
    }

    #[test]
    fn token_errors() {
        assert!(load_token(env(&[])).is_err());
        assert!(load_token(env(&[("HEXKIT_MCP_TOKEN", "  ")])).is_err());
        assert!(load_token(env(&[
            ("HEXKIT_MCP_TOKEN", "a"),
            ("HEXKIT_MCP_TOKEN_FILE", "/x")
        ]))
        .is_err());
        assert!(load_token(env(&[("HEXKIT_MCP_TOKEN_FILE", "/nonexistent/hexkit")])).is_err());
    }
}
