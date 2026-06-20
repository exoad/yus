setlocal indentexpr=GetYusIndent()
setlocal indentkeys=!^F,o,O
setlocal shiftwidth=4
setlocal expandtab

function! GetYusIndent() abort
  let line = getline(v:lnum)
  let prev = v:lnum > 1 ? getline(v:lnum - 1) : ''

  if line =~ '^\s*$'
    return -1
  endif

  if prev =~ '^\s\{4\}[a-z][a-z0-9_-]*\s*$'
    return 8
  endif

  if prev =~ '^[a-z][a-z0-9_-]*\s*$'
    return 4
  endif

  if prev =~ '^\s\{4\}\S'
    return 4
  endif

  if prev =~ '^\s\{8\}'
    return 8
  endif

  if line =~ '^\S'
    return 0
  endif

  return indent(v:lnum - 1)
endfunction
