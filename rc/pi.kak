# kak-pi: PI agent integration for Kakoune
# Loaded via: eval %sh{ kak-pi init }

require-module menu

declare-option str pi_status ""

# ---------------------------------------------------------------------------
# Faces — use terminal attributes so they work with any colorscheme
# ---------------------------------------------------------------------------

# Faces for full-line background coloring
# +r swaps fg↔bg so syntax colors become backgrounds
# +F fully final — overrides everything including show-whitespaces +f faces
face global PiYouLine       +rbF@keyword   # keyword bg + bold + fully final
face global PiAssistantLine +rbF@function  # function bg + bold + fully final
face global PiToolLine      +rbF@meta      # meta bg + bold + fully final
face global PiToolOutput    +dF@meta       # meta bg + dim + fully final (tool results)
face global PiInfoLine      +F@comment     # comment face + fully final
face global PiErrorLine     +rbF@Error     # error bg + bold + fully final

# ---------------------------------------------------------------------------
# Highlighters for *pi* buffer
# ---------------------------------------------------------------------------

# Set filetype to markdown for PI's response content (headers, bold, code, tables)
hook global BufCreate \*pi\* %{
    set-option buffer filetype markdown
}

# Dynamic full-line highlighting (shadow.kak technique)
# Recalculates on every idle event — searches buffer for labels,
# applies line-level background faces using add-highlighter line N face
define-command -hidden pi-update-highlights %{
    add-highlighter -override window/pi-lines group
    # You: lines
    try %{
        evaluate-commands -draft %{
            execute-keys <percent> s '^You: [^\n]*' <ret> <a-s>
            evaluate-commands -itersel %{
                add-highlighter window/pi-lines/ line %val{cursor_line} PiYouLine
            }
        }
    }
    # PI: lines
    try %{
        evaluate-commands -draft %{
            execute-keys <percent> s '^PI:$' <ret> <a-s>
            evaluate-commands -itersel %{
                add-highlighter window/pi-lines/ line %val{cursor_line} PiAssistantLine
            }
        }
    }
    # $ command lines
    try %{
        evaluate-commands -draft %{
            execute-keys <percent> s '^\$ [^\n]*' <ret> <a-s>
            evaluate-commands -itersel %{
                add-highlighter window/pi-lines/ line %val{cursor_line} PiToolLine
            }
        }
    }
    # Tool output: lines between $ command and next blank line/label
    # Select regions from $ line to next You:/PI:/[/blank, then highlight each inner line
    try %{
        evaluate-commands -draft %{
            execute-keys <percent> s '^\$ [^\n]*\n((?!You: |PI:$|\[|$)[^\n]*\n)*' <ret> <a-s>
            evaluate-commands -itersel %{
                # Split selection into lines and highlight each
                execute-keys <a-s>
                evaluate-commands -itersel %{
                    add-highlighter window/pi-lines/ line %val{cursor_line} PiToolOutput
                }
            }
        }
    }
    # [info] lines: [edited ...], [created ...], [exit ...]
    try %{
        evaluate-commands -draft %{
            execute-keys <percent> s '^\[[^\]]+\]$' <ret> <a-s>
            evaluate-commands -itersel %{
                add-highlighter window/pi-lines/ line %val{cursor_line} PiInfoLine
            }
        }
    }
    # [error: ...] lines
    try %{
        evaluate-commands -draft %{
            execute-keys <percent> s '^\[error:[^\]]+\]$' <ret> <a-s>
            evaluate-commands -itersel %{
                add-highlighter window/pi-lines/ line %val{cursor_line} PiErrorLine
            }
        }
    }
}

# Trigger highlight updates when viewing *pi* buffer
hook global WinDisplay \*pi\* %{
    pi-update-highlights
    hook -group pi-highlights window NormalIdle .* pi-update-highlights
    hook -group pi-highlights window InsertIdle .* pi-update-highlights
}

# Clean up when leaving *pi* buffer
hook global WinDisplay (?!\*pi\*).* %{
    remove-hooks window pi-highlights
    try %{ remove-highlighter window/pi-lines }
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

define-command pi-open -docstring 'Open *pi* scratch buffer' %{
  evaluate-commands %sh{
    tmpdir="${TMPDIR:-/tmp}"
    socket="$tmpdir/kak-pi/$kak_session/sock"
    if [ ! -S "$socket" ]; then
      printf "fail 'kak-pi: not running (use pi-start)'\n"
      exit
    fi
    printf "edit -scratch '*pi*'\n"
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
    # match: ── edit: <path> ── or ── new: <path> ──
    path=$(printf '%s' "$line" | sed -n 's/^── \(edit\|new\): \(.*[^ ]\) \(─\)*$/\2/p')
    if [ -z "$path" ]; then
      # try stripping trailing dashes with spaces
      path=$(printf '%s' "$line" | sed -n 's/^── \(edit\|new\): \(.*\) ─.*$/\2/p')
    fi
    if [ -n "$path" ]; then
      escaped_path=$(printf '%s' "$path" | sed "s/'/''/g")
      printf "edit '%s'\n" "$escaped_path"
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
