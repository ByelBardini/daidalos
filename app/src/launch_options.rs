//! Os argumentos de linha de comando do app. O `main.rs` passa os
//! argumentos recebidos; aqui só se decide o que eles ligam.

use thiserror::Error;

/// A flag que abre a moldura com a cena de carga (spec §9).
pub const STRESS_SCENE_FLAG: &str = "--stress-scene";

/// A flag que sobe o servidor MCP, sem janela.
pub const MCP_FLAG: &str = "--mcp";

/// O que o viewport desenha ao abrir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SceneMode {
    /// A moldura sem documento: só o grid.
    #[default]
    Normal,
    /// A cena de carga sintética com o contador de fps no rodapé.
    Stress,
}

/// Argumento que o app não conhece, citando o recebido e o aceito.
///
/// # Examples
///
/// ```
/// use daidalos_app::launch_options::{LaunchOptions, LaunchOptionsError};
///
/// let refused = LaunchOptions::parse(["daidalos-app", "--fast"]).unwrap_err();
/// assert_eq!(refused, LaunchOptionsError::UnknownArgument { argument: "--fast".into() });
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LaunchOptionsError {
    /// O argumento não é nenhum dos aceitos.
    #[error("unknown argument `{argument}`, expected one of: {STRESS_SCENE_FLAG}, {MCP_FLAG}")]
    UnknownArgument {
        /// O argumento recebido.
        argument: String,
    },
}

/// O que a linha de comando pediu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LaunchOptions {
    /// O modo de cena do viewport.
    pub scene: SceneMode,
    /// Sobe o servidor MCP no lugar da janela.
    pub mcp: bool,
}

impl LaunchOptions {
    /// Lê os argumentos como o sistema os entrega: o primeiro é o nome do
    /// programa e fica de fora.
    ///
    /// # Errors
    ///
    /// [`LaunchOptionsError::UnknownArgument`] no primeiro argumento que não
    /// é `--stress-scene` nem `--mcp`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::launch_options::{LaunchOptions, SceneMode};
    ///
    /// let options = LaunchOptions::parse(["daidalos-app", "--stress-scene"])?;
    /// assert_eq!(options.scene, SceneMode::Stress);
    /// # Ok::<(), daidalos_app::launch_options::LaunchOptionsError>(())
    /// ```
    pub fn parse<I, S>(arguments: I) -> Result<Self, LaunchOptionsError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut options = Self::default();
        for argument in arguments.into_iter().skip(1) {
            let argument = argument.as_ref();
            match argument {
                STRESS_SCENE_FLAG => options.scene = SceneMode::Stress,
                MCP_FLAG => options.mcp = true,
                _ => {
                    return Err(LaunchOptionsError::UnknownArgument {
                        argument: argument.to_owned(),
                    });
                }
            }
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_name_alone_opens_the_normal_scene() {
        let options = LaunchOptions::parse(["daidalos-app"]).expect("no arguments is valid");
        assert_eq!(options.scene, SceneMode::Normal);
    }

    #[test]
    fn no_arguments_at_all_opens_the_normal_scene() {
        let options = LaunchOptions::parse(Vec::<String>::new()).expect("empty is valid");
        assert_eq!(options.scene, SceneMode::Normal);
    }

    #[test]
    fn stress_flag_opens_the_stress_scene() {
        let options =
            LaunchOptions::parse(["daidalos-app", "--stress-scene"]).expect("the flag is known");
        assert_eq!(options.scene, SceneMode::Stress);
    }

    #[test]
    fn program_name_is_not_read_as_a_flag() {
        let options = LaunchOptions::parse(["--stress-scene"]).expect("only the program name");
        assert_eq!(options.scene, SceneMode::Normal);
    }

    #[test]
    fn mcp_flag_turns_the_mcp_server_on() {
        let options = LaunchOptions::parse(["daidalos-app", "--mcp"]).expect("the flag is known");
        assert!(options.mcp);
        assert_eq!(options.scene, SceneMode::Normal);
    }

    #[test]
    fn without_the_mcp_flag_the_window_opens() {
        let options = LaunchOptions::parse(["daidalos-app"]).expect("no arguments is valid");
        assert!(!options.mcp);
    }

    #[test]
    fn unknown_argument_is_refused_citing_it_and_the_accepted_list() {
        let refused = LaunchOptions::parse(["daidalos-app", "--stress-scene", "--fps"])
            .expect_err("--fps is not an argument");
        assert_eq!(
            refused.to_string(),
            "unknown argument `--fps`, expected one of: --stress-scene, --mcp"
        );
    }
}
