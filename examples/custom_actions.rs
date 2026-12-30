use tourbillon::{
    actions::{Actions, default_actions_builder},
    engine::Engine,
    icon::{Icon, SFSymbolConfiguration},
    index::RawIndex,
};

struct ShellCommand {
    command: String,
}

impl Actions for ShellCommand {
    fn call_action(&self) {
        std::process::Command::new("sh")
            .arg("-c")
            .arg(&self.command)
            .spawn()
            .ok();
    }

    fn index_for_action(&self) -> tourbillon::index::RawIndex<'_> {
        RawIndex {
            action_id: self.action_id(),
            alternate_names: &[],
            name: &self.command,
        }
    }

    fn action_id(&self) -> &str {
        "shell_command"
    }

    fn icon(&self) -> Option<tourbillon::icon::Icon> {
        Some(Icon::SFSymbol(SFSymbolConfiguration::new(
            "globe".to_string(),
        )))
    }
}

fn custom_actions_builder() -> Vec<Box<dyn Actions>> {
    default_actions_builder()
        .into_iter()
        .chain(
            vec![Box::new(ShellCommand {
                command: "echo \"Hello, World!\"".to_string(),
            })]
            .into_iter()
            .map(|x| x as _),
        )
        .collect()
}

fn main() {
    let eng = Engine::new(Box::new(custom_actions_builder));

    let results = eng.query_actions("echo").0;

    eng.open_action(&results, 0)
        .expect("Couldn't open the action");

    for result in &results.results {
        dbg!(result.index_for_action());
    }
}
