# kak-pi: PI agent integration for Kakoune
# Loaded via: eval %sh{ kak-pi init }

require-module menu

declare-option -hidden str pi_status ""
declare-option -hidden str pi_model ""
declare-option -hidden str pi_thinking ""
declare-option -hidden str pi_tokens ""
declare-option -hidden str pi_context ""
declare-option -hidden str pi_provider ""
declare-option -hidden str pi_editor_prefill ""
declare-option -hidden str pi_fork_entry_id ""
declare-option -hidden bool pi_running false

# ---------------------------------------------------------------------------
# Faces for *pi* buffer labels
# ---------------------------------------------------------------------------

face global PiYouLabel  +rb@keyword
face global PiPiLabel   +rb@function
face global PiToolLabel +di@comment
face global PiThinking  +di@comment

# ---------------------------------------------------------------------------
# Buffer setup for *pi*
# ---------------------------------------------------------------------------

hook -group pi global BufCreate \*pi\* %{
    set-option buffer filetype markdown
    set-option buffer modelinefmt '{StatusLineMode}PI{StatusLine} %opt{pi_status} {StatusLineInfo}(%opt{pi_provider}) %opt{pi_model}{StatusLine} {StatusLineValue}%opt{pi_thinking}{StatusLine} %opt{pi_tokens} %opt{pi_context} {{mode_info}}'
    add-highlighter buffer/pi-wrap wrap -word -indent
    map buffer normal <ret> ': pi-navigate<ret>'
}

hook -group pi global WinDisplay \*pi\* %{
    add-highlighter -override window/pi-you-label   regex '^\*\*You:\*\*' 0:PiYouLabel
    add-highlighter -override window/pi-slash-cmd   regex '^\*\*You:\*\* (/\S+)' 1:PiToolLabel
    add-highlighter -override window/pi-pi-label    regex '^\*\*PI:\*\*' 0:PiPiLabel
    add-highlighter -override window/pi-bash-label  regex '\*`\$ [^`]*`\*' 0:PiToolLabel
    add-highlighter -override window/pi-read-label  regex '\*`read [^`]*`\*' 0:PiToolLabel
    add-highlighter -override window/pi-edit-label  regex '\*edited `[^`]*`\*' 0:PiToolLabel
    add-highlighter -override window/pi-new-label   regex '\*created `[^`]*`\*' 0:PiToolLabel
    add-highlighter -override window/pi-error-label regex '\*\*error:\*\*' 0:PiPiLabel
    add-highlighter -override window/pi-thinking regions
    add-highlighter -override window/pi-thinking/content region '<thinking>' '</thinking>' fill PiThinking
}

hook -group pi global WinDisplay (?!\*pi\*).* %{
    try %{ remove-highlighter window/pi-you-label }
    try %{ remove-highlighter window/pi-pi-label }
    try %{ remove-highlighter window/pi-bash-label }
    try %{ remove-highlighter window/pi-read-label }
    try %{ remove-highlighter window/pi-edit-label }
    try %{ remove-highlighter window/pi-new-label }
    try %{ remove-highlighter window/pi-error-label }
    try %{ remove-highlighter window/pi-thinking }
}

# ---------------------------------------------------------------------------
# Auto-start helper — ensures daemon is running before any command
# ---------------------------------------------------------------------------

define-command -hidden pi-ensure-running %{
  evaluate-commands %sh{
    tmpdir="${TMPDIR:-/tmp}"
    socket="$tmpdir/kak-pi/$kak_session/sock"
    [ -S "$socket" ] && exit

    kak-pi start --session "$kak_session" --client "$kak_client" --cwd "$(pwd)" \
      </dev/null >/dev/null 2>&1 &

    sleep 0.3

    if [ ! -S "$socket" ]; then
      printf "fail 'kak-pi: daemon failed to start'\n"
      exit
    fi

    # Register state hooks on first start
    printf "pi-register-hooks\n"
    printf "echo 'pi: started'\n"
  }
}

define-command -hidden pi-register-hooks %{
  remove-hooks global pi-state
  hook -group pi-state global NormalIdle .* %{
    nop %sh{
      [ -S "${TMPDIR:-/tmp}/kak-pi/$kak_session/sock" ] || exit
      kak-pi msg state --client "$kak_client" --file "$kak_buffile" \
        --selection "$kak_selection" --line "$kak_cursor_line" \
        --col "$kak_cursor_column" --language "$kak_opt_filetype" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
  hook -group pi-state global InsertIdle .* %{
    nop %sh{
      [ -S "${TMPDIR:-/tmp}/kak-pi/$kak_session/sock" ] || exit
      kak-pi msg state --client "$kak_client" --file "$kak_buffile" \
        --line "$kak_cursor_line" --col "$kak_cursor_column" \
        --language "$kak_opt_filetype" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
  hook -group pi-state global FocusIn .* %{
    nop %sh{
      [ -S "${TMPDIR:-/tmp}/kak-pi/$kak_session/sock" ] || exit
      kak-pi msg state --client "$kak_client" --file "$kak_buffile" \
        --line "$kak_cursor_line" --col "$kak_cursor_column" \
        --language "$kak_opt_filetype" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
}

# Auto-stop daemon when Kakoune session ends
hook -always global KakEnd .* %{
  nop %sh{
    tmpdir="${TMPDIR:-/tmp}"
    pidfile="$tmpdir/kak-pi/$kak_session/pid"
    [ -f "$pidfile" ] || exit
    kill "$(cat "$pidfile")" 2>/dev/null
  }
}

# ---------------------------------------------------------------------------
# All pi-* commands — always available, auto-start daemon as needed
# ---------------------------------------------------------------------------

define-command pi-start -docstring 'Start PI agent daemon' %{
  pi-ensure-running
}

define-command pi-stop -docstring 'Stop PI daemon' %{
  nop %sh{
    kak-pi msg simple --type shutdown --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
  remove-hooks global pi-state
  echo 'pi: stopped'
}

define-command pi-open -docstring 'Open *pi* buffer' %{
  try %{ buffer '*pi*' } catch %{ pi-ensure-running; try %{ buffer '*pi*' } catch %{ echo 'no *pi* buffer yet' } }
}

define-command pi-ask -docstring 'Prompt for a message and send to PI (Esc with text → compose)' %{
  pi-ensure-running
  prompt -on-abort %{
    evaluate-commands %sh{
      # If user had text when they pressed Esc, open compose with it
      if [ -n "$kak_text" ]; then
        escaped=$(printf '%s' "$kak_text" | sed "s/'/''/g")
        printf "pi-compose-with '%s'\n" "$escaped"
      fi
    }
  } "PI: " %{
    nop %sh{
      kak-pi msg prompt --client "$kak_client" --message "$kak_text" \
        --file "$kak_buffile" --selection "$kak_selection" \
        --line "$kak_cursor_line" --col "$kak_cursor_column" \
        --language "$kak_opt_filetype" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
}

define-command -hidden pi-compose-with -params 1 %{
  edit -scratch *pi-input*
  execute-keys "i%arg{1}<esc>"
  map buffer normal <ret> ': pi-send-compose<ret>'
  alias buffer w pi-send-compose
  alias buffer wq pi-send-compose
}

define-command pi-compose -docstring 'Open scratch buffer for multi-line PI input' %{
  pi-ensure-running
  edit -scratch *pi-input*
  map buffer normal <ret> ': pi-send-compose<ret>'
  alias buffer w pi-send-compose
  alias buffer wq pi-send-compose
}

define-command pi-steer -docstring 'Send a steering message to PI' %{
  pi-ensure-running
  prompt "Steer: " %{
    nop %sh{
      kak-pi msg steer --client "$kak_client" --message "$kak_text" \
        | kak-pi send --session "$kak_session" --stdin &
    }
    echo 'steered'
  }
}

define-command pi-follow-up -docstring 'Queue follow-up message for after agent finishes' %{
  pi-ensure-running
  prompt "Follow-up: " %{
    nop %sh{
      kak-pi msg follow-up --client "$kak_client" --message "$kak_text" \
        | kak-pi send --session "$kak_session" --stdin &
    }
    echo 'follow-up queued'
  }
}

define-command pi-abort -docstring 'Abort current PI operation' %{
  nop %sh{
    kak-pi msg simple --type abort --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
  echo 'aborted'
}

define-command pi-explain -docstring 'Ask PI to explain selected code' %{ pi-ensure-running; pi-send-with-action "Explain this code" }
define-command pi-fix -docstring 'Ask PI to fix selected code' %{ pi-ensure-running; pi-send-with-action "Fix this code" }
define-command pi-refactor -docstring 'Ask PI to refactor selected code' %{ pi-ensure-running; pi-send-with-action "Refactor this code" }
define-command pi-test -docstring 'Ask PI to write tests for selected code' %{ pi-ensure-running; pi-send-with-action "Write tests for this code" }
define-command pi-doc -docstring 'Ask PI to document selected code' %{ pi-ensure-running; pi-send-with-action "Document this code" }

define-command pi-new-session -docstring 'Start a new PI conversation session' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type new-session --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-model -docstring 'Set PI model (provider + model ID)' %{
  pi-ensure-running
  prompt "Provider: " %{
    evaluate-commands -save-regs p %{
      set-register p %val{text}
      prompt "Model ID: " %{
        nop %sh{
          kak-pi msg set-model --client "$kak_client" \
            --provider "$kak_reg_p" --model-id "$kak_text" \
            | kak-pi send --session "$kak_session" --stdin &
        }
      }
    }
  }
}

define-command pi-cycle-model -docstring 'Cycle to next available model' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type cycle-model --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-models -docstring 'Pick model from available models' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type get-available-models --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-thinking -docstring 'Cycle PI thinking level' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type cycle-thinking --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-thinking-level -docstring 'Set thinking level' %{
  pi-ensure-running
  menu \
    'off'     'nop %sh{ kak-pi msg set-thinking-level --client "$kak_client" --level off     | kak-pi send --session "$kak_session" --stdin & }' \
    'minimal' 'nop %sh{ kak-pi msg set-thinking-level --client "$kak_client" --level minimal | kak-pi send --session "$kak_session" --stdin & }' \
    'low'     'nop %sh{ kak-pi msg set-thinking-level --client "$kak_client" --level low     | kak-pi send --session "$kak_session" --stdin & }' \
    'medium'  'nop %sh{ kak-pi msg set-thinking-level --client "$kak_client" --level medium  | kak-pi send --session "$kak_session" --stdin & }' \
    'high'    'nop %sh{ kak-pi msg set-thinking-level --client "$kak_client" --level high    | kak-pi send --session "$kak_session" --stdin & }' \
    'xhigh'   'nop %sh{ kak-pi msg set-thinking-level --client "$kak_client" --level xhigh   | kak-pi send --session "$kak_session" --stdin & }'
}

define-command pi-compact -docstring 'Compact PI conversation context' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type compact --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-toggle-thinking -docstring 'Toggle display of PI thinking blocks' %{
  nop %sh{
    kak-pi msg simple --type toggle-thinking --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-stats -docstring 'Refresh token usage and cost in statusline' %{
  nop %sh{
    kak-pi msg simple --type get-stats --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-auto-compaction -docstring 'Toggle auto-compaction' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type toggle-auto-compaction --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-auto-retry -docstring 'Toggle auto-retry' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type toggle-auto-retry --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-abort-retry -docstring 'Abort current retry' %{
  nop %sh{
    kak-pi msg simple --type abort-retry --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-bash -docstring 'Run bash command via PI (tracked in session)' %{
  pi-ensure-running
  prompt "$ " %{
    nop %sh{
      kak-pi msg bash-cmd --client "$kak_client" --command "$kak_text" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
}

define-command pi-abort-bash -docstring 'Abort running bash command' %{
  nop %sh{
    kak-pi msg simple --type abort-bash --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-export -docstring 'Export session to HTML' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type export-html --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-session -docstring 'Show session info and stats' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type get-session-info --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-fork -docstring 'Fork conversation from previous message' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type get-fork-messages --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-resume -docstring 'Resume a different session' %{
  pi-ensure-running
  evaluate-commands %sh{
    cwd_encoded=$(pwd | sed 's|^/||; s|[/\\:]|-|g')
    session_dir="$HOME/.pi/agent/sessions/--${cwd_encoded}--"
    if [ ! -d "$session_dir" ]; then
      session_dir="$HOME/.pi/agent/sessions"
    fi
    if [ ! -d "$session_dir" ]; then
      printf "echo 'no sessions found'\n"
      exit
    fi
    items=""
    for f in $(ls -t "$session_dir"/*.jsonl 2>/dev/null); do
      [ -f "$f" ] || continue
      raw_name=$(basename "$f" .jsonl)
      date_part=$(printf '%s' "$raw_name" | sed 's/T/ /; s/-\([0-9][0-9]\)-\([0-9][0-9]\)-[0-9]*Z_.*/:\1/; s/_.*$//')
      raw_msg=$(grep -m1 '"role":"user"' "$f" 2>/dev/null | sed 's/.*"text":"\([^"]*\)".*/\1/')
      msg=$(printf '%s' "$raw_msg" | sed 's/.*\\n\\n//' | head -c 45)
      [ -z "$msg" ] && msg="(empty)"
      label="${date_part} | ${msg}"
      label=$(printf '%s' "$label" | sed "s/'/''/g")
      escaped_f=$(printf '%s' "$f" | sed "s/'/''/g")
      items="$items '$label' 'nop %sh{ kak-pi msg switch-session --client \"\$kak_client\" --session-path \"$escaped_f\" | kak-pi send --session \"\$kak_session\" --stdin & }'"
    done
    if [ -z "$items" ]; then
      printf "echo 'no sessions found'\n"
    else
      printf "menu %s\n" "$items"
    fi
  }
}

define-command pi-copy -docstring 'Copy last PI response to register' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type get-last-assistant-text --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-name -docstring 'Set session display name' %{
  pi-ensure-running
  prompt "Name: " %{
    nop %sh{
      kak-pi msg session-name --client "$kak_client" --name "$kak_text" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
}

define-command pi-commands -docstring 'Pick and run a slash command' %{
  pi-ensure-running
  nop %sh{
    kak-pi msg simple --type get-commands --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-widgets -docstring 'Show active PI widgets' %{
  evaluate-commands %sh{
    items=""
    eval set -- "$kak_quoted_buflist"
    for buf; do
      case "$buf" in
        '*pi-widget-'*)
          escaped=$(printf '%s' "$buf" | sed "s/'/''/g")
          items="$items '$buf' 'buffer ''$escaped'''"
          ;;
      esac
    done
    if [ -z "$items" ]; then
      printf "echo 'no active widgets'\n"
    else
      printf "menu %s\n" "$items"
    fi
  }
}

define-command pi-hotkeys -docstring 'Show PI key mappings' %{
  info -title "PI Hotkeys" "a  ask          m  pick model    /  slash commands
s  steer         M  cycle model   b  bash command
f  follow-up     t  cycle think   e  export HTML
c  compose       T  set think     y  copy response
o  open buffer   k  compact       i  session info
q  abort         n  new session   N  name session
F  fork          r  resume        w  widgets
S  refresh stats x  stop          ?  this help"
}

define-command pi-reload -params 1 -docstring 'Reload buffer from disk' %{
  evaluate-commands -buffer %arg{1} %{ edit! %val{buffile} }
}

# ---------------------------------------------------------------------------
# Hidden: menu callbacks (called by daemon-generated menus)
# ---------------------------------------------------------------------------

define-command -hidden pi-select-model -params 2 %{
  nop %sh{
    kak-pi msg set-model --client "$kak_client" \
      --provider "$1" --model-id "$2" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command -hidden pi-select-fork %{
  # Fork already happened — send edited text as new prompt
  nop %sh{
    kak-pi msg prompt --client "$kak_client" --message "$kak_text" \
      --file "$kak_buffile" --selection "$kak_selection" \
      --line "$kak_cursor_line" --col "$kak_cursor_column" \
      --language "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command -hidden pi-select-command -params 1 %{
  nop %sh{
    kak-pi msg prompt --client "$kak_client" --message "/$1" \
      --file "$kak_buffile" --selection "$kak_selection" \
      --line "$kak_cursor_line" --col "$kak_cursor_column" \
      --language "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command -hidden pi-editor-submit -params 1 %{
  execute-keys '%"ty'
  nop %sh{
    kak-pi msg ui-response --id "$1" --value "$kak_reg_t" --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
  delete-buffer *pi-editor*
}

# ---------------------------------------------------------------------------
# Hidden: internal helpers
# ---------------------------------------------------------------------------

define-command -hidden pi-send-compose %{
  execute-keys '%"ty'
  nop %sh{
    kak-pi msg prompt --client "$kak_client" --message "$kak_reg_t" \
      --file "$kak_buffile" --selection "$kak_selection" \
      --line "$kak_cursor_line" --col "$kak_cursor_column" \
      --language "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
  delete-buffer *pi-input*
}

define-command -hidden pi-send-with-action -params 1 %{
  nop %sh{
    kak-pi msg prompt --client "$kak_client" --message "$1" \
      --file "$kak_buffile" --selection "$kak_selection" \
      --line "$kak_cursor_line" --col "$kak_cursor_column" \
      --language "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command -hidden pi-navigate %{
  evaluate-commands -save-regs l %{
    execute-keys 'x"ly'
    evaluate-commands %sh{
      line="$kak_reg_l"

    # Match: *`read path`* or *`read path:start-end`*
    read_path=$(printf '%s' "$line" | sed -n 's/.*\*`read \(.*\)`\*.*/\1/p')
    if [ -n "$read_path" ]; then
      file=$(printf '%s' "$read_path" | sed 's/:[0-9-]*$//')
      start_line=$(printf '%s' "$read_path" | sed -n 's/.*:\([0-9]*\)-[0-9]*/\1/p')
      end_line=$(printf '%s' "$read_path" | sed -n 's/.*:[0-9]*-\([0-9]*\)/\1/p')
      if [ -z "$start_line" ]; then
        start_line=$(printf '%s' "$read_path" | sed -n 's/.*:\([0-9]*\)$/\1/p')
      fi
      case "$file" in
        "~"*) file="$HOME${file#\~}" ;;
      esac
      if [ -f "$file" ]; then
        escaped=$(printf '%s' "$file" | sed "s/'/''/g")
        if [ -n "$start_line" ] && [ -n "$end_line" ]; then
          printf "edit '%s' %s; select %s.1,%s.999999\n" "$escaped" "$start_line" "$start_line" "$end_line"
        elif [ -n "$start_line" ]; then
          printf "edit '%s' %s\n" "$escaped" "$start_line"
        else
          printf "edit '%s'\n" "$escaped"
        fi
      fi
      exit
    fi

    # Match: *`$ command`*
    bash_cmd=$(printf '%s' "$line" | sed -n 's/.*\*`\$ \(.*\)`\*.*/\1/p')
    if [ -n "$bash_cmd" ]; then
      output=$(eval "$bash_cmd" 2>&1 | head -50)
      if [ -n "$output" ]; then
        escaped_output=$(printf '%s' "$output" | sed "s/'/''/g")
        escaped_cmd=$(printf '%s' "$bash_cmd" | sed "s/'/''/g")
        printf "info -title '$ %s' '%s'\n" "$escaped_cmd" "$escaped_output"
      else
        printf "echo 'no output'\n"
      fi
      exit
    fi

    # Match: *edited `path`* or *created `path`*
    path=$(printf '%s' "$line" | sed -n 's/.*\*edited `\(.*\)`\*.*/\1/p; s/.*\*created `\(.*\)`\*.*/\1/p')
    if [ -n "$path" ]; then
      case "$path" in
        "~"*) path="$HOME${path#\~}" ;;
      esac
      if [ -f "$path" ]; then
        escaped=$(printf '%s' "$path" | sed "s/'/''/g")
        printf "edit '%s'\n" "$escaped"
      fi
    fi
    }
  }
}

# ---------------------------------------------------------------------------
# UI Response helpers (called by daemon-generated kak -p commands)
# ---------------------------------------------------------------------------

define-command -hidden pi-ui-respond -params 2 %{
  nop %sh{
    kak-pi msg ui-response --id "$1" --value "$2" --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command -hidden pi-ui-respond-confirm -params 2 %{
  nop %sh{
    case "$2" in
      y|Y|yes|Yes|YES) confirmed=true ;;
      *) confirmed=false ;;
    esac
    kak-pi msg ui-confirm --id "$1" --client "$kak_client" --confirmed "$confirmed" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

# ---------------------------------------------------------------------------
# User mode — always available
# ---------------------------------------------------------------------------

declare-user-mode pi
map global pi a ': pi-ask<ret>'              -docstring 'ask'
map global pi s ': pi-steer<ret>'            -docstring 'steer'
map global pi f ': pi-follow-up<ret>'        -docstring 'follow-up'
map global pi c ': pi-compose<ret>'          -docstring 'compose'
map global pi o ': pi-open<ret>'             -docstring 'open buffer'
map global pi q ': pi-abort<ret>'            -docstring 'abort'
map global pi n ': pi-new-session<ret>'      -docstring 'new session'
map global pi m ': pi-models<ret>'           -docstring 'pick model'
map global pi M ': pi-cycle-model<ret>'      -docstring 'cycle model'
map global pi t ': pi-thinking<ret>'         -docstring 'cycle thinking'
map global pi T ': pi-thinking-level<ret>'   -docstring 'set thinking level'
map global pi k ': pi-compact<ret>'          -docstring 'compact'
map global pi / ': pi-commands<ret>'         -docstring 'slash commands'
map global pi b ': pi-bash<ret>'             -docstring 'bash command'
map global pi e ': pi-export<ret>'           -docstring 'export HTML'
map global pi y ': pi-copy<ret>'             -docstring 'copy last response'
map global pi i ': pi-session<ret>'          -docstring 'session info'
map global pi N ': pi-name<ret>'             -docstring 'name session'
map global pi F ': pi-fork<ret>'             -docstring 'fork'
map global pi r ': pi-resume<ret>'           -docstring 'resume session'
map global pi S ': pi-stats<ret>'            -docstring 'refresh stats'
map global pi x ': pi-stop<ret>'             -docstring 'stop'
map global pi w ': pi-widgets<ret>'          -docstring 'widgets'
map global pi ? ': pi-hotkeys<ret>'          -docstring 'show hotkeys'
