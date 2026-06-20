" Syntax highlighting for the yus config DSL (VDF-style property blocks)

if exists('b:current_syntax')
  finish
endif

syn case match

syn match yusHeader "^// yus actions.*$"
syn match yusHeaderCont "^//\s.*$" contains=yusDslKeyword
syn keyword yusDslKeyword namespace entry-id alias cmd hotkey Structure contained
syn match yusComment "\%(^// yus actions\)\@<!//.*$" contains=@Spell

syn match yusNamespace /^\zs[a-z][a-z0-9_-]*\ze\s*$/
syn match yusEntry /^\s\{4\}\zs[a-z][a-z0-9_-]*\ze\s*$/

syn match yusPropLine /^\s\{8\}\S/ contains=yusProp,yusPropValue
syn keyword yusProp alias cmd hotkey contained
syn match yusPropValue /^\s\{8\}\(?:alias\|cmd\|hotkey\)\s\+\zs.*$/ contained contains=@yusCmdContent

syn cluster yusCmdContent contains=yusPick,yusString,yusEnvVar,yusHomePath,yusAbsPath,yusShellAnd,yusShellOr,yusShellSemi

syn match yusPick /\<pick:\d\+\>/ contained
syn region yusString start=/"/ skip=/\\"/ end=/"/ contained contains=@Spell
syn match yusEnvVar /\$[A-Za-z_][A-Za-z0-9_]*/ contained
syn match yusHomePath #\~/\S*# contained
syn match yusAbsPath #/\S\+# contained
syn match yusShellAnd #&&# contained
syn match yusShellOr #||# contained
syn match yusShellSemi #;# contained

hi def link yusHeader     Title
hi def link yusHeaderCont Comment
hi def link yusDslKeyword Keyword
hi def link yusComment    Comment
hi def link yusNamespace  Type
hi def link yusEntry      Function
hi def link yusProp       Keyword
hi def link yusPropValue  String
hi def link yusPick       Special
hi def link yusString     String
hi def link yusEnvVar     Constant
hi def link yusHomePath   Directory
hi def link yusAbsPath    Directory
hi def link yusShellAnd   Operator
hi def link yusShellOr    Operator
hi def link yusShellSemi  Operator

let b:current_syntax = 'yus'
