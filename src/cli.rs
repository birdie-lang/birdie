pub fn help(path: &[&str]) -> String {
    if let ["completion", shell, ..] = path {
        let load = match *shell {
            "bash" | "zsh" => format!("source <(birdie completion {shell})"),
            "fish" => "birdie completion fish | source".into(),
            "powershell" => "birdie completion powershell | Out-String | Invoke-Expression".into(),
            _ => return help(&["completion"]),
        };
        return format!(
            "Generate the autocompletion script for {shell}.

To load completions in your current shell session:

  {load}

Usage:
  birdie completion {shell} [flags]

Flags:
  -h, --help              help for {shell}
      --no-descriptions   disable completion descriptions"
        );
    }

    match path.first().copied().unwrap_or("") {
        "help" => {
            "Help provides help for any command in the application.
Simply type birdie help [path to command] for full details.

Usage:
  birdie help [command] [flags]

Flags:
  -h, --help   help for help"
        }
        "repl" => {
            "Start an interactive Birdie session

Usage:
  birdie repl [flags]

Flags:
  -h, --help   help for repl"
        }
        "run" => {
            "Run a Birdie file (use - to read from stdin)

Usage:
  birdie run <file> [flags]

Examples:
  birdie run factorial.bd
  birdie run - < factorial.bd

Flags:
  -h, --help   help for run"
        }
        "completion" => {
            "Generate the autocompletion script for birdie for the specified shell.
See each sub-command's help for details on how to use the generated script.

Usage:
  birdie completion [command]

Available Commands:
  bash        Generate the autocompletion script for bash
  fish        Generate the autocompletion script for fish
  powershell  Generate the autocompletion script for powershell
  zsh         Generate the autocompletion script for zsh

Flags:
  -h, --help   help for completion

Use \"birdie completion [command] --help\" for more information about a command."
        }
        _ => {
            "Run Birdie programs or start an interactive session

Usage:
  birdie [flags]
  birdie [command]

Available Commands:
  completion  Generate the autocompletion script for the specified shell
  help        Help about any command
  repl        Start an interactive Birdie session
  run         Run a Birdie file (use - to read from stdin)

Flags:
  -h, --help      help for birdie
  -v, --version   version for birdie

Use \"birdie [command] --help\" for more information about a command."
        }
    }
    .to_owned()
}

pub fn completion(shell: &str, descriptions: bool) -> String {
    let script = match shell {
        "bash" => {
            r#"_birdie() {
    local word="${COMP_WORDS[COMP_CWORD]}" option description
    COMPREPLY=()
    if [[ ${COMP_WORDS[1]} == run && $COMP_CWORD -gt 1 && $word != -* ]]; then
        local IFS=$'\n'
        COMPREPLY=( $(compgen -f -X '!*.bd' -- "$word") $(compgen -d -- "$word") )
        return
    fi
    while IFS=$'\t' read -r option description; do
        [[ $option == :* ]] && break
        COMPREPLY+=("$option")
    done < <(birdie __complete "${COMP_WORDS[@]:1:$((COMP_CWORD-1))}" "$word" 2>/dev/null)
}
complete -o filenames -F _birdie birdie"#
        }
        "zsh" => {
            r#"#compdef birdie
_birdie() {
    if [[ $words[2] == run && $CURRENT -gt 2 && $PREFIX != -* ]]; then
        _files -g '*.bd'
        return
    fi
    local -a suggestions
    local line
    while IFS= read -r line; do
        [[ $line == :* ]] && break
        suggestions+=("${line/$'\t'/:}")
    done < <(birdie __complete "${(@)words[2,CURRENT]}" 2>/dev/null)
    _describe 'birdie' suggestions
}
if [[ $ZSH_EVAL_CONTEXT == *:file ]]; then compdef _birdie birdie; else _birdie; fi"#
        }
        "fish" => {
            r#"function __birdie_complete
    set -l args (commandline -opc)
    set -e args[1]
    set -l word (commandline -ct)
    if test "$args[1]" = run; and not string match -q -- '-*' "$word"
        __fish_complete_suffix .bd
    else
        birdie __complete $args "$word" 2>/dev/null | string match -rv '^:'
    end
end
complete -c birdie -f -a '(__birdie_complete)'"#
        }
        "powershell" => {
            r#"Register-ArgumentCompleter -Native -CommandName birdie -ScriptBlock {
    param($word, $command)
    $parts = @($command.CommandElements | Select-Object -Skip 1 | ForEach-Object { $_.ToString() })
    if ($parts[0] -eq 'run' -and $word -notlike '-*') {
        Get-ChildItem "$word*.bd" -Name
        return
    }
    if (!$word) { $parts += '' }
    birdie __complete @parts 2>$null | Where-Object { $_ -notlike ':*' } | ForEach-Object {
        $name, $tip = $_ -split '\t', 2
        if (!$tip) { $tip = $name }
        [System.Management.Automation.CompletionResult]::new($name, $name, 'ParameterValue', $tip)
    }
}"#
        }
        _ => return help(&["completion"]),
    };
    if descriptions {
        script.to_owned()
    } else {
        script.replace("__complete", "__completeNoDesc")
    }
}

// Keep the completion protocol understood by previously installed scripts.
pub fn complete(args: &[&str], descriptions: bool) {
    let Some((&prefix, path)) = args.split_last() else {
        return;
    };
    let suggest = |word: &str, description: &str| {
        if word.starts_with(prefix) {
            if descriptions {
                println!("{word}\t{description}");
            } else {
                println!("{word}");
            }
        }
    };
    let path = path.strip_prefix(&["help"]).unwrap_or(path);
    let (directive, name) = if prefix.starts_with('-') {
        let command = path.last().copied().unwrap_or("birdie");
        let help = format!("help for {command}");
        suggest("--help", &help);
        suggest("-h", &help);
        if path.is_empty() {
            suggest("--version", "version for birdie");
            suggest("-v", "version for birdie");
        } else if matches!(path, ["completion", _]) {
            suggest("--no-descriptions", "disable completion descriptions");
        }
        (4, "NoFileComp")
    } else {
        match path {
            [] => {
                suggest(
                    "completion",
                    "Generate the autocompletion script for the specified shell",
                );
                suggest("help", "Help about any command");
                suggest("repl", "Start an interactive Birdie session");
                suggest("run", "Run a Birdie file (use - to read from stdin)");
                (4, "NoFileComp")
            }
            ["completion"] => {
                for shell in ["bash", "fish", "powershell", "zsh"] {
                    suggest(
                        shell,
                        &format!("Generate the autocompletion script for {shell}"),
                    );
                }
                (4, "NoFileComp")
            }
            ["completion", ..] | ["run", "--help"] => (4, "NoFileComp"),
            ["run", ..] => {
                println!("bd");
                (8, "FilterFileExt")
            }
            _ => (0, "Default"),
        }
    };
    println!(":{directive}");
    eprintln!("Completion ended with directive: ShellCompDirective{name}");
}
