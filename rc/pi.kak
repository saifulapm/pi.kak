# kak-pi: PI agent integration for Kakoune
# Loaded via: eval %sh{ kak-pi init }

require-module menu

declare-option -hidden str pi_status ""
declare-option -hidden str pi_model ""
declare-option -hidden str pi_thinking ""
declare-option -hidden str pi_tokens ""
declare-option -hidden str pi_context ""
declare-option -hidden str pi_provider ""

# ---------------------------------------------------------------------------
# Faces for *pi* buffer labels
# ---------------------------------------------------------------------------

# You/PI labels: reversed semantic faces = solid colored background
# +F = fully final, overrides markdown bold/italic styling on these tokens
face global PiYouLabel  +rbF@keyword   # keyword color as bg, bold, final
face global PiPiLabel   +rbF@function  # function color as bg, bold, final
# Tool labels: dim + italic, blends into background
face global PiToolLabel +diF@comment   # comment color, dim italic, final
# Thinking block: faded italic
face global PiThinking  +di@comment    # dim italic comment color

# ---------------------------------------------------------------------------
# Highlighters for *pi* buffer
# ---------------------------------------------------------------------------

hook global BufCreate \*pi\* %{
    set-option buffer filetype markdown
    set-option buffer modelinefmt '{StatusLineMode}PI{StatusLine} %opt{pi_status} {StatusLineInfo}(%opt{pi_provider}) %opt{pi_model}{StatusLine} {StatusLineValue}%opt{pi_thinking}{StatusLine} %opt{pi_tokens} %opt{pi_context} {{mode_info}}'
}

# Inline highlights on top of markdown — applied per window
hook global WinDisplay \*pi\* %{
    # **You:** label
    add-highlighter -override window/pi-you-label   regex '^\*\*You:\*\*' 0:PiYouLabel
    # **PI:** label
    add-highlighter -override window/pi-pi-label    regex '^\*\*PI:\*\*' 0:PiPiLabel
    # *`$ command`* bash tool labels
    add-highlighter -override window/pi-bash-label  regex '^\*`\$ [^`]*`\*' 0:PiToolLabel
    # *`read path`* read tool labels
    add-highlighter -override window/pi-read-label  regex '^\*`read [^`]*`\*' 0:PiToolLabel
    # *edited `path`* file edit labels
    add-highlighter -override window/pi-edit-label  regex '^\*edited `[^`]*`\*' 0:PiToolLabel
    # *created `path`* file create labels
    add-highlighter -override window/pi-new-label   regex '^\*created `[^`]*`\*' 0:PiToolLabel
    # **error:** label
    add-highlighter -override window/pi-error-label regex '^\*\*error:\*\*' 0:PiPiLabel
    # Thinking blocks: <thinking>...</thinking> region with faded fill
    add-highlighter -override window/pi-thinking regions
    add-highlighter -override window/pi-thinking/content region '<thinking>' '</thinking>' fill PiThinking
}

# Clean up when leaving *pi* buffer
hook global WinDisplay (?!\*pi\*).* %{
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
# Core
# ---------------------------------------------------------------------------

define-command pi-start -docstring 'Start PI daemon for this session' %{
  evaluate-commands %sh{
    tmpdir="${TMPDIR:-/tmp}"
    socket="$tmpdir/kak-pi/$kak_session/sock"

    if [ -S "$socket" ]; then
      printf "echo 'pi: already running'\n"
      exit
    fi

    kak-pi start --session "$kak_session" --client "$kak_client" --cwd "$(pwd)" \
      </dev/null >/dev/null 2>&1 &

    sleep 0.3

    if [ ! -S "$socket" ]; then
      printf "fail 'kak-pi: daemon failed to start'\n"
      exit
    fi

    printf "echo 'pi: started'\n"
  }
}

define-command pi-stop -docstring 'Stop PI daemon' %{
  nop %sh{
    printf '{"type":"shutdown","client":"%s"}' "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-open -docstring 'Open *pi* buffer' %{
  evaluate-commands %sh{
    tmpdir="${TMPDIR:-/tmp}"
    socket="$tmpdir/kak-pi/$kak_session/sock"
    if [ ! -S "$socket" ]; then
      printf "fail 'kak-pi: not running (use pi-start)'\n"
      exit
    fi
    printf "try %%{ buffer '*pi*' } catch %%{ fail 'kak-pi: no *pi* buffer yet (send a prompt first)' }\n"
  }
}

# ---------------------------------------------------------------------------
# Prompting
# ---------------------------------------------------------------------------

define-command pi-ask -docstring 'Prompt for a message and send to PI' %{
  prompt "PI: " %{
    evaluate-commands %sh{
      escaped_text=$(printf '%s' "$kak_text" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
      escaped_sel=$(printf '%s' "$kak_selection" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
      escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
      printf '{"type":"prompt","message":"%s","client":"%s","context":{"file":"%s","selection":"%s","cursor":{"line":%s,"col":%s},"language":"%s"}}' \
        "$escaped_text" "$kak_client" "$escaped_file" "$escaped_sel" \
        "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
}

define-command pi-compose -docstring 'Open scratch buffer for multi-line PI input' %{
  edit -scratch *pi-input*
  map buffer normal <ret> ': pi-send-compose<ret>'
}

define-command -hidden pi-send-compose %{
  execute-keys '%"ty'
  evaluate-commands %sh{
    escaped_text=$(printf '%s' "$kak_reg_t" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
    escaped_sel=$(printf '%s' "$kak_selection" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
    escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    printf '{"type":"prompt","message":"%s","client":"%s","context":{"file":"%s","selection":"%s","cursor":{"line":%s,"col":%s},"language":"%s"}}' \
      "$escaped_text" "$kak_client" "$escaped_file" "$escaped_sel" \
      "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
  delete-buffer *pi-input*
}

define-command pi-steer -docstring 'Send a steering message to PI' %{
  prompt "Steer: " %{
    evaluate-commands %sh{
      escaped_text=$(printf '%s' "$kak_text" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
      printf '{"type":"steer","message":"%s","client":"%s"}' \
        "$escaped_text" "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
}

define-command pi-abort -docstring 'Abort current PI operation' %{
  nop %sh{
    printf '{"type":"abort","client":"%s"}' "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

# ---------------------------------------------------------------------------
# Selection shortcuts
# ---------------------------------------------------------------------------

define-command pi-explain -docstring 'Ask PI to explain selected code' %{
  pi-send-with-action "Explain this code"
}

define-command pi-fix -docstring 'Ask PI to fix selected code' %{
  pi-send-with-action "Fix this code"
}

define-command pi-refactor -docstring 'Ask PI to refactor selected code' %{
  pi-send-with-action "Refactor this code"
}

define-command pi-test -docstring 'Ask PI to write tests for selected code' %{
  pi-send-with-action "Write tests for this code"
}

define-command pi-doc -docstring 'Ask PI to document selected code' %{
  pi-send-with-action "Document this code"
}

define-command -hidden pi-send-with-action -params 1 %{
  evaluate-commands %sh{
    escaped_action=$(printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    escaped_sel=$(printf '%s' "$kak_selection" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
    escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    printf '{"type":"prompt","message":"%s","client":"%s","context":{"file":"%s","selection":"%s","cursor":{"line":%s,"col":%s},"language":"%s"}}' \
      "$escaped_action" "$kak_client" "$escaped_file" "$escaped_sel" \
      "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

# ---------------------------------------------------------------------------
# Session & Model
# ---------------------------------------------------------------------------

define-command pi-new-session -docstring 'Start a new PI conversation session' %{
  nop %sh{
    printf '{"type":"new-session","client":"%s"}' "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-model -docstring 'Set PI model (provider + model ID)' %{
  prompt "Provider: " %{
    evaluate-commands %sh{
      provider=$(printf '%s' "$kak_text" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
      printf "prompt 'Model ID: ' %%{ evaluate-commands %%sh{\n"
      printf "  model_id=\$(printf '%%s' \"\$kak_text\" | sed -e 's/\\\\\\\\/\\\\\\\\\\\\\\\\/g' -e 's/\"/\\\\\\\\\"/g')\n"
      printf "  printf '{\"type\":\"set-model\",\"client\":\"%%s\",\"provider\":\"%s\",\"model_id\":\"%%s\"}' \"\$kak_client\" \"\$model_id\" \\\\\n" "$provider"
      printf "    | kak-pi send --session \"\$kak_session\" --stdin &\n"
      printf "} }\n"
    }
  }
}

define-command pi-thinking -docstring 'Cycle PI thinking level' %{
  nop %sh{
    printf '{"type":"cycle-thinking","client":"%s"}' "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-compact -docstring 'Compact PI conversation context' %{
  nop %sh{
    printf '{"type":"compact","client":"%s"}' "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-stats -docstring 'Refresh token usage and cost in statusline' %{
  nop %sh{
    printf '{"type":"get-stats","client":"%s"}' "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-toggle-thinking -docstring 'Toggle display of PI thinking blocks' %{
  nop %sh{
    printf '{"type":"toggle-thinking","client":"%s"}' "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-reload -params 1 -docstring 'Reload buffer from disk' %{
  evaluate-commands -buffer %arg{1} %{ edit! %val{buffile} }
}

# ---------------------------------------------------------------------------
# Navigation
# ---------------------------------------------------------------------------

hook global BufCreate \*pi\* %{
  map buffer normal <ret> ': pi-navigate<ret>'
}

define-command -hidden pi-navigate %{
  evaluate-commands %sh{
    line="$kak_selection"

    # Match: *`read path`* or *`read path:start-end`*
    read_path=$(printf '%s' "$line" | sed -n 's/^\*`read \(.*\)`\*$/\1/p')
    if [ -n "$read_path" ]; then
      # Extract path and optional line range
      file=$(printf '%s' "$read_path" | sed 's/:[0-9-]*$//')
      start_line=$(printf '%s' "$read_path" | sed -n 's/.*:\([0-9]*\).*/\1/p')
      # Expand ~ to HOME
      case "$file" in
        "~"*) file="$HOME${file#\~}" ;;
      esac
      if [ -f "$file" ]; then
        escaped=$(printf '%s' "$file" | sed "s/'/''/g")
        if [ -n "$start_line" ]; then
          printf "edit '%s' %s\n" "$escaped" "$start_line"
        else
          printf "edit '%s'\n" "$escaped"
        fi
      fi
      exit
    fi

    # Match: *edited `path`* or *created `path`*
    path=$(printf '%s' "$line" | sed -n 's/^\*\(edited\|created\) `\(.*\)`\*$/\2/p')
    if [ -n "$path" ] && [ -f "$path" ]; then
      escaped=$(printf '%s' "$path" | sed "s/'/''/g")
      printf "edit '%s'\n" "$escaped"
    fi
  }
}

# ---------------------------------------------------------------------------
# UI Response helpers
# ---------------------------------------------------------------------------

define-command pi-ui-respond -params 2 -docstring 'Send UI response with value (id, value)' %{
  nop %sh{
    id=$(printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    value=$(printf '%s' "$2" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    printf '{"type":"ui-response","id":"%s","client":"%s","value":"%s"}' \
      "$id" "$kak_client" "$value" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command pi-ui-respond-confirm -params 2 -docstring 'Send UI confirm response (id, y/n)' %{
  nop %sh{
    id=$(printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    case "$2" in
      y|Y|yes|Yes|YES) confirmed=true ;;
      *) confirmed=false ;;
    esac
    printf '{"type":"ui-response","id":"%s","client":"%s","confirmed":%s}' \
      "$id" "$kak_client" "$confirmed" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

# ---------------------------------------------------------------------------
# Hooks — push editor state to daemon
# ---------------------------------------------------------------------------

hook global NormalIdle .* %{
  evaluate-commands %sh{
    tmpdir="${TMPDIR:-/tmp}"
    socket="$tmpdir/kak-pi/$kak_session/sock"
    [ ! -S "$socket" ] && exit
    escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    escaped_sel=$(printf '%s' "$kak_selection" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
    printf '{"type":"state","client":"%s","file":"%s","selection":"%s","cursor":{"line":%s,"col":%s},"language":"%s"}' \
      "$kak_client" "$escaped_file" "$escaped_sel" \
      "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

hook global InsertIdle .* %{
  evaluate-commands %sh{
    tmpdir="${TMPDIR:-/tmp}"
    socket="$tmpdir/kak-pi/$kak_session/sock"
    [ ! -S "$socket" ] && exit
    escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    escaped_sel=$(printf '%s' "$kak_selection" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
    printf '{"type":"state","client":"%s","file":"%s","selection":"%s","cursor":{"line":%s,"col":%s},"language":"%s"}' \
      "$kak_client" "$escaped_file" "$escaped_sel" \
      "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

hook global FocusIn .* %{
  evaluate-commands %sh{
    tmpdir="${TMPDIR:-/tmp}"
    socket="$tmpdir/kak-pi/$kak_session/sock"
    [ ! -S "$socket" ] && exit
    escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    escaped_sel=$(printf '%s' "$kak_selection" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
    printf '{"type":"state","client":"%s","file":"%s","selection":"%s","cursor":{"line":%s,"col":%s},"language":"%s"}' \
      "$kak_client" "$escaped_file" "$escaped_sel" \
      "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}
