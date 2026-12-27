# Sourced by scripts/finish-windows.sh and its test: does a finish run need the Windows tests?
# windows_wanted GATE_ARGS CRATES: GATE_ARGS are the gate.sh arguments of the run (`-p CRATE` ...: those crates; `--affected`:
# the selection; none: everything); CRATES is the `crates` line of `cargo xtask affected` (`all` or crate names), read for --affected.
# Succeeds when the run covers core-workspace or cli, the crates with Windows-only behavior (paths, processes).
windows_wanted() {
  local args=$1 crates=$2 w
  case " $args " in
    *" -p "*)
      for w in core-workspace cli; do
        case " $args " in *" -p $w "*) return 0 ;; esac
      done
      return 1
      ;;
    *" --affected "*) ;;
    *) return 0 ;;
  esac
  [ "$crates" = all ] && return 0
  for w in core-workspace cli; do
    case " $crates " in *" $w "*) return 0 ;; esac
  done
  return 1
}
