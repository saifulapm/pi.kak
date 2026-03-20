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
face global PiYouLabel  +rb@keyword   # keyword color as bg, bold
face global PiPiLabel   +rb@function  # function color as bg, bold
# Tool labels: dim + italic, blends into background
face global PiToolLabel +di@comment   # comment color, dim italic
# Thinking block: faded italic
face global PiThinking  +di@comment   # dim italic comment color

# ---------------------------------------------------------------------------
# Buffer setup for *pi*
# ---------------------------------------------------------------------------

hook global BufCreate \*pi\* %{
    set-option buffer filetype markdown
    set-option buffer modelinefmt '{StatusLineMode}PI{StatusLine} %opt{pi_status} {StatusLineInfo}(%opt{pi_provider}) %opt{pi_model}{StatusLine} {StatusLineValue}%opt{pi_thinking}{StatusLine} %opt{pi_tokens} %opt{pi_context} {{mode_info}}'
    add-highlighter buffer/pi-wrap wrap -word -indent
    map buffer normal <ret> ': pi-navigate<ret>'
}

# Inline highlights on top of markdown — applied per window
hook global WinDisplay \*pi\* %{
    add-highlighter -override window/pi-you-label   regex '^\*\*You:\*\*' 0:PiYouLabel
    add-highlighter -override window/pi-pi-label    regex '^\*\*PI:\*\*' 0:PiPiLabel
    add-highlighter -override window/pi-bash-label  regex '^\*`\$ [^`]*`\*' 0:PiToolLabel
    add-highlighter -override window/pi-read-label  regex '^\*`read [^`]*`\*' 0:PiToolLabel
    add-highlighter -override window/pi-edit-label  regex '^\*edited `[^`]*`\*' 0:PiToolLabel
    add-highlighter -override window/pi-new-label   regex '^\*created `[^`]*`\*' 0:PiToolLabel
    add-highlighter -override window/pi-error-label regex '^\*\*error:\*\*' 0:PiPiLabel
    add-highlighter -override window/pi-thinking regions
    add-highlighter -override window/pi-thinking/content region '<thinking>' '</thinking>' fill PiThinking
}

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
# pi-start — the only initially visible command
# On success, defines all pi-* commands. On stop, removes them.
# ---------------------------------------------------------------------------

define-command pi-start -docstring 'Start PI agent daemon' %{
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

    printf "pi-define-commands\n"
    printf "echo 'pi: started'\n"
  }
}

# Auto-stop daemon when Kakoune session ends
hook global KakEnd .* %{
  nop %sh{
    tmpdir="${TMPDIR:-/tmp}"
    socket="$tmpdir/kak-pi/$kak_session/sock"
    [ -S "$socket" ] || exit
    printf '{"type":"shutdown","client":"%s"}' "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin 2>/dev/null &
  }
}

# ---------------------------------------------------------------------------
# Hidden: defines all pi-* commands (called by pi-start on success)
# ---------------------------------------------------------------------------

define-command -hidden pi-define-commands %{

  define-command pi-stop -docstring 'Stop PI daemon' %{
    nop %sh{
      printf '{"type":"shutdown","client":"%s"}' "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
    pi-remove-commands
    echo 'pi: stopped'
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
}

# ---------------------------------------------------------------------------
# Hidden: internal helpers
# ---------------------------------------------------------------------------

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

define-command -hidden pi-navigate %{
  evaluate-commands -save-regs l %{
    execute-keys 'x"ly'
    evaluate-commands %sh{
      line="$kak_reg_l"

    # Match: *`read path`* or *`read path:start-end`*
    read_path=$(printf '%s' "$line" | sed -n 's/^\*`read \(.*\)`\*.*$/\1/p')
    if [ -n "$read_path" ]; then
      file=$(printf '%s' "$read_path" | sed 's/:[0-9-]*$//')
      start_line=$(printf '%s' "$read_path" | sed -n 's/.*:\([0-9]*\).*/\1/p')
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

    # Match: *`$ command`*
    bash_cmd=$(printf '%s' "$line" | sed -n 's/^\*`\$ \(.*\)`\*.*$/\1/p')
    if [ -n "$bash_cmd" ]; then
      # Look for expand file for this line
      tmpdir="${TMPDIR:-/tmp}"
      expand_file="$tmpdir/kak-pi/$kak_session/expand/$kak_cursor_line"
      if [ -f "$expand_file" ]; then
        printf "edit -scratch '*pi-expand*'\n"
        printf "execute-keys '%%d|cat %s<ret>'\n" "$expand_file"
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
}

define-command -hidden pi-remove-commands %{
  try %{ delete-command pi-stop }
  try %{ delete-command pi-open }
  try %{ delete-command pi-ask }
  try %{ delete-command pi-compose }
  try %{ delete-command pi-steer }
  try %{ delete-command pi-abort }
  try %{ delete-command pi-explain }
  try %{ delete-command pi-fix }
  try %{ delete-command pi-refactor }
  try %{ delete-command pi-test }
  try %{ delete-command pi-doc }
  try %{ delete-command pi-new-session }
  try %{ delete-command pi-model }
  try %{ delete-command pi-thinking }
  try %{ delete-command pi-compact }
  try %{ delete-command pi-stats }
  try %{ delete-command pi-toggle-thinking }
  try %{ delete-command pi-reload }
}

# ---------------------------------------------------------------------------
# UI Response helpers (called by daemon-generated kak -p commands)
# ---------------------------------------------------------------------------

define-command -hidden pi-ui-respond -params 2 %{
  evaluate-commands %sh{
    id="$1"
    value=$(printf '%s' "$2" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    printf '{"type":"ui-response","id":"%s","value":"%s","client":"%s"}' \
      "$id" "$value" "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command -hidden pi-ui-respond-confirm -params 2 %{
  evaluate-commands %sh{
    id="$1"
    answer="$2"
    case "$answer" in
      y|Y|yes|Yes|YES) confirmed="true" ;;
      *) confirmed="false" ;;
    esac
    printf '{"type":"ui-response","id":"%s","confirmed":%s,"client":"%s"}' \
      "$id" "$confirmed" "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

# ---------------------------------------------------------------------------
# State hooks — only active when daemon is running
# ---------------------------------------------------------------------------

hook global NormalIdle .* %{
  evaluate-commands %sh{
    [ -S "${TMPDIR:-/tmp}/kak-pi/$kak_session/sock" ] || exit
    escaped_sel=$(printf '%s' "$kak_selection" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
    escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    printf '{"type":"state","client":"%s","file":"%s","selection":"%s","cursor":{"line":%s,"col":%s},"language":"%s"}' \
      "$kak_client" "$escaped_file" "$escaped_sel" \
      "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

hook global InsertIdle .* %{
  evaluate-commands %sh{
    [ -S "${TMPDIR:-/tmp}/kak-pi/$kak_session/sock" ] || exit
    escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    printf '{"type":"state","client":"%s","file":"%s","selection":"","cursor":{"line":%s,"col":%s},"language":"%s"}' \
      "$kak_client" "$escaped_file" \
      "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

hook global FocusIn .* %{
  evaluate-commands %sh{
    [ -S "${TMPDIR:-/tmp}/kak-pi/$kak_session/sock" ] || exit
    escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    printf '{"type":"state","client":"%s","file":"%s","selection":"","cursor":{"line":%s,"col":%s},"language":"%s"}' \
      "$kak_client" "$escaped_file" \
      "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}
