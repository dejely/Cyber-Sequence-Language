# Cyber Sequence Language (CSL)

This repository implements a scanner, a recursive descent parser, and a
tree-walking evaluator. Lab 4 Weeks 1–3 add print and expression statements,
variable declarations, lookup, assignment, and nested lexical blocks. Lab 5
Week 1 adds `if`/`else`, `while`, and `for` control flow. Week 2 adds
short-circuiting `and`/`or`, function declarations, calls, and closures.
Week 3 adds early returns, returned closures, native functions, and a call-depth limit.
Declaration annotations add validated metadata to `var` declarations.
CSL monitoring operations remain deferred.

## Running the interpreter

Build with `./build.sh`, then use `./run` or `./run --repl` to start the
program REPL. Enter one expression, `print expression;`, `var name = value;`,
a complete `{ ... }` block, a complete `if`, `while`, or `for` statement, or a
complete `fun` declaration per line. Expressions echo their values (a call
echoes its result), print statements print once, and declarations are silent. Variables persist across inputs and errors. It continues after scanning,
parsing, or runtime errors. `./run --parse`
starts an AST-printing REPL. Ctrl-D ends the session on
Unix. Each entered line starts at source line 1, and the `> ` prompt is printed
before each read, including the final read that reaches EOF.

Use `./run <file>` to execute a program: statements run in order, and only
`print` statements produce output. Declarations, print statements, and expression
statements require a semicolon; blocks end with `}` and need no semicolon.
The Lab 0 `hello.src` fixture is now a real CSL print program, with the same
expected greeting. File extensions do not change execution behavior. Use
`./run --parse <file>` for expression ASTs, `./run --eval <file>` for expression
values, or `./run --tokenize <file>` for the unchanged Lab 1 token output.

For example, `./run --parse tests/lab2/precedence.csl` prints:

```text
1.0 2.0 3.0 * + 4.0 -
```

Successful files exit 0. Scanning or parsing errors go to stderr and exit 65,
with no program output, ASTs, or tokens printed to stdout. Runtime errors exit 70;
output from earlier statements remains visible. Argument and file-access errors exit 1.
The REPL reports errors on stderr and stays open; reaching EOF exits 0 even if
an earlier entry failed.

For the Week 1 statement example, run `./run examples/lab4/week1.csl`:

```csl
print "Hello!";
print 2 + 3;
2 + 3;
```

This prints `Hello!` and `5` on separate lines. The last statement evaluates
without printing. `Stmt::Print` and `Stmt::Expression` both reuse the existing
expression evaluator; the statement kind controls whether its value is printed.

For Week 2, run `./run examples/lab4/week2.csl`. It declares a fruit, stock, sales,
and price; updates the stock; and prints `banana`, `9`, and `15`. In the REPL:

```text
> var stock = 12;
> stock = stock - 3
9
> print stock;
9
```

For Week 3, run `./run examples/lab4/week3.csl`. A banana stall records two sales,
using a nested discount price while updating stock and revenue in the outer
scope. It prints `4`, `3`, `banana`, `15`, `23`, and `5` on separate lines.
The discount and sale variables disappear when their blocks end.

The [Lab 4 brief](docs/labs/lab4.md) links the course requirements and records
which weekly features are implemented. The [Lab 5 brief](docs/labs/lab5.md)
does the same for control flow and functions.

### Lab 5 Week 3 showcase

Run `./run examples/lab5/sign_in_summary.csl`. The program uses two returned
counters to summarize a fixed sample of sign-in batches. It reports six
attempts, three failures, and a review message when the failure count meets
the threshold.

## Grammar

The implemented expression grammar follows the
[Lab 2 brief](docs/labs/lab2.md). Precedence increases from equality through
primary expressions; assignment has the lowest precedence:

```text
expression → assignment
assignment → IDENTIFIER "=" assignment | logicOr
logicOr    → logicAnd ( "or" logicAnd )*
logicAnd   → equality ( "and" equality )*
equality   → comparison ( ( "!=" | "==" ) comparison )*
comparison → term ( ( ">" | ">=" | "<" | "<=" ) term )*
term       → factor ( ( "-" | "+" ) factor )*
factor     → unary ( ( "/" | "*" ) unary )*
unary      → ( "!" | "-" ) unary | call
call       → primary ( "(" arguments? ")" )*
arguments  → expression ( "," expression )*
primary    → NUMBER | STRING | "true" | "false" | "nil" | IDENTIFIER | "(" expression ")"

expressionFile → expression ( ";" expression )* ";"? EOF
expressionRepl → expression ";"? EOF

program     → declaration* EOF
declaration → annotation* varDecl | funDecl | statement
annotation  → "@" IDENTIFIER ( "(" STRING? ")" )?
funDecl     → "fun" IDENTIFIER "(" parameters? ")" block
parameters  → IDENTIFIER ( "," IDENTIFIER )*
varDecl     → "var" IDENTIFIER ( "=" expression )? ";"
statement   → printStmt | returnStmt | exprStmt | block | ifStmt | whileStmt | forStmt
block       → "{" declaration* "}"
printStmt   → "print" expression ";"
returnStmt  → "return" expression? ";"
exprStmt    → expression ";"
ifStmt      → "if" "(" expression ")" statement ( "else" statement )?
whileStmt   → "while" "(" expression ")" statement
forStmt     → "for" "(" ( annotation* varDecl | exprStmt | ";" )
                  expression? ";"
                  expression? ")" statement
programRepl → ( annotation* varDecl | funDecl | statement | expression ";"? ) EOF
```

Branches and loop bodies are `statement`, not `declaration`, so
`if (x) var y = 1;` is a static error; wrap a declaration in braces.
Because a branch can itself be an `if`, `else if` needs no extra rule. A
dangling `else` binds to the nearest unmatched `if`: the innermost
`if_statement` call is the one still parsing when `else` arrives.
`for` never reaches the evaluator. The parser desugars it into blocks and
`while`, as described under [Control flow](#control-flow-and-functions).

A call is a postfix operator applied to whatever expression precedes the `(`,
not "a name followed by parentheses". So `f(1)(2)` calls the result of
`f(1)`, and `(f)(1)` is the same call as `f(1)`. A function body is a block, so
`fun f() print 1;` is a static error. Repeated parameter names, as in
`fun f(a, a) {}`, are rejected statically. In postfix AST output a call prints
its callee, its arguments, and then `call/N`, where N is the argument count:
`f(1)(2, a or b)` prints `f 1.0 call/1 2.0 a b or call/2`. Logical operators
print like binary ones: `a or b and c` prints `a b c and or`.

Binary operators associate to the left: `10 - 3 - 2` prints
`10.0 3.0 - 2.0 -`. Unary operators nest to the right: `--10` prints
`10.0 - -`. Parentheses produce an explicit `group` node in the AST, but the printer omits
the group marker because postfix order already preserves grouping. Thus
`(1 + 2) * 3` prints `1.0 2.0 + 3.0 *`. Ordinary integral numbers
print with `.0`, strings print their contents without quotes, booleans print `true` or
`false`, and `nil` prints `nil`. These are tree representations, not results:
even `1 / 0` is a valid expression to parse.

In `--parse` and `--eval` modes, files may contain several expressions separated
by semicolons, with an optional
final semicolon. Newlines remain whitespace, so a file expression may span
lines. The REPL accepts one complete expression per entry, also with an optional
final semicolon; it does not collect multiline expressions. Print statements and
variable declarations require a semicolon even in the default REPL. A REPL block
must fit on one input line; its internal statements still require semicolons.
Neither interface
silently accepts trailing tokens. Empty or comment-only input in expression modes is an error, as
in the laboratory examples, and repeated semicolons create empty expressions
that are also rejected.

Programs may be empty or contain only comments; both execute without output.
In script mode, expression-statement values are discarded but still evaluated,
so `1 / 0;` reports a runtime error. Only `print` writes program output.
All script statements are parsed before any execute; syntax errors prevent
the entire program from running.

In expression modes, after a file parsing error, the parser skips through the next semicolon and
tries the following expression. It collects diagnostics in source order and
rejects the whole file if any expression failed. Without a semicolon, recovery
reaches EOF. For example, `1 + ;` on line 1 followed by `2 * ;` on line 2
reports both errors:

```text
[line 1] Error at ';': Expect expression.
[line 2] Error at ';': Expect expression.
```

Program recovery also stops before an `@`, `fun`, `var`, `print`, `return`, `{`, `if`,
`while`, or `for` statement starter
and preserves a closing `}` for the block that owns it. A stray `}` at top level
is diagnosed and consumed. Errors inside nested blocks are collected in source
order; EOF before a closing brace reports `Expect '}' after block.`. Syntax errors
anywhere reject the entire program, including earlier valid statements.

Assignment associates to the right: `a = b = 7` stores `7` in both existing
bindings and evaluates to `7`. Its postfix AST is `a b 7.0 = =`. Only a bare
identifier is an assignment target; `(a) = 7` and `1 = 7` are static errors.
Declarations are accepted in programs and the default REPL; `--parse` and
`--eval` retain their expression-only interfaces. Unary `+`, `break`, anonymous functions, arrays,
and CSL rules remain outside the grammar. Chained comparisons are parsed left to right; the evaluator
checks operand types at runtime. The scanner's existing numeric and raw-string
rules still apply: exponent syntax is unsupported, oversized numbers are
rejected, and large or small values may print in scientific notation. AST string
output preserves embedded newlines and backslashes without display escaping;
token output escapes control characters and backslashes. A lexical error rejects scanning before
the parser runs.

## Declaration annotations

Annotations are actual `@` syntax attached to a declaration in the AST. They
record documentation and deprecation metadata for readers and future tools.
They differ from `//` comments, which the scanner discards.

```csl
@deprecated("Use freshFruit instead")
@doc("Legacy fruit name")
var oldFruit = "banana";
@doc("Current fruit") var freshFruit = "mango";
print oldFruit; // banana: no warning or automatic behavior
```

| Annotation | Accepted forms | Meaning |
| --- | --- | --- |
| `deprecated` | `@deprecated`, `@deprecated()`, `@deprecated("message")` | Marks a declaration as discouraged, optionally recording a replacement message. |
| `doc` | `@doc("description")` | Records documentation for a declaration. |

Annotations precede `var` declarations at the top level, inside blocks, and in
`for` initializers. Multiple different annotations attach to the next declaration
in source order. Spaces, newlines, and comments may separate them; no semicolon
separates an annotation from its declaration. A name may appear only once on a
declaration. Names are case-sensitive identifiers and remain ordinary identifiers
elsewhere. Arguments are raw string literals using CSL's existing string rules;
expressions, named arguments, multiple arguments, and trailing commas are rejected.
Empty strings are allowed. In the line-based REPL, enter the annotations and their
whole declaration on the same input line.

Both annotations are **metadata-only**: the evaluator runs initializers normally,
keeps ordinary scope and assignment rules, and emits no warnings. Metadata stays
on the declaration AST; it is not stored on runtime values, inherited by later
declarations, or available through reflection. No declaration executes before
the entire file passes parsing.

Unknown names (including `@entry` and `@GLOBAL`), duplicates, malformed arguments,
and annotations before statements, expressions, or blocks are static errors with
line-numbered diagnostics on stderr and file exit 65. For example:

```csl
@entry var main;                 // invalid: unknown annotation
@doc() var fruit;                // invalid: description is required
@deprecated print "old";        // invalid: target must be a var declaration
@deprecated @deprecated var x;   // invalid: duplicate annotation
```

Run `./run examples/annotations.csl` for a working example (prints `banana`,
`mango`, and `5`). Invalid examples are executable rejection fixtures in
[`tests/annotations/`](tests/annotations/). See the
[annotation design](docs/annotations.md) for grammar and extension boundaries.
`--tokenize` exposes `AT` tokens; `--parse` and `--eval` retain their expression-only
interfaces and reject declarations, including annotated ones.

Functions exist since Lab 5 Week 2, but annotations stay `var`-only:
`@deprecated fun f() {}` is rejected with `Annotations must precede a 'var'
declaration.`, and `fn` is an ordinary identifier. Function annotations, `@entry`
auto-invocation, custom annotations, runtime reflection, and warning emission are
unsupported future work. GLOBAL/LOCAL explanatory comments about variable scope
are separate from language annotations.

## Tests

Run the six laboratory suites and annotation suite after building:

```sh
./build.sh
python3 run_tests.py tests/lab0
python3 run_tests.py tests/lab1
python3 run_tests.py tests/lab2
python3 run_tests.py tests/lab3
python3 run_tests.py tests/lab4
python3 run_tests.py tests/lab5
python3 run_tests.py tests/annotations
cargo test
```

The course harness is downloaded by CI from
[`cmsc-124-harness/v1.1`](https://github.com/WhiteLicorice/cmsc-124-harness/blob/v1.1/run_tests.py)
and is ignored locally. Lab 0 and Lab 1 retain their sidecar expectations.
Lab 2 uses inline `// expect:` and `// expect error:` annotations. Lab 3 adds
`// expect runtime error:` checks for runtime failures. Rust tests also
check exact diagnostics, suppression of partial output, CLI arguments, and
REPL continuation. Lab 4 tests plain file execution, explicit output, discarded
values, variables, assignment order, redeclarations, nested lookup, shadowing,
outward assignment, scope exit, and static/runtime errors. The manifest discovers
all `.csl` fixtures, with inline expectations and no execution flag. REPL
integration tests check scope restoration after success and errors. Lab 5
tests every `if` branch, truthy and falsey conditions, a missing `else`,
`else if` chains, the dangling `else`, nested conditionals, `while` and `for`
loops (including zero iterations, empty clauses, and loop-variable scope), and
static and runtime errors. Untaken branches and skipped loop bodies contain
`1 / 0`, so a test fails if they run. Week 2 adds `and`/`or` result values,
precedence, and short-circuiting (a skipped operand divides by zero, assigns,
or calls a printing function); calls with zero and several arguments, argument
order, function values, local parameters, fresh per-call scope, the
lexical-scope distinguishing test, recursion, mutual recursion, functions as
arguments, and arity, non-callable, and malformed-declaration errors. Closure
fixtures show escaping counters with independent state, captured parameters,
shared scopes, a closure outliving its block, and loop capture. Week 3 tests
early returns, returned counters, native results and errors, and recovery
from a call-depth error. CI runs all six
laboratory suites, the annotation suite, and `cargo test`.

- Jemarco Briz ([Jmbriz123](https://github.com/Jmbriz123))
- Dejel Cyrus De Asis ([dejely](https://github.com/dejely))

## Overview

CSL is a proposed dynamically typed language for people describing authorized
monitoring and response sequences: watch an event source, group or count events
within a time window, require a capability, then describe an alert or inspection.
Its intended syntax combines explicit punctuation with domain words such as
`watch`, `source`, and `sequence`. This CMSC 124 prototype currently implements
lexical scanning, expression parsing, expression evaluation, and basic statements. Lab 1 covers the scanner, diagnostics,
tests, and lexical specification; Lab 2 adds expression ASTs and printing;
Lab 3 adds the tree-walking evaluator and runtime errors; Lab 4 Week 1 adds
print and expression statements in programs; Week 2 adds global variables and
assignment; Week 3 adds blocks and nested lexical lookup. Event
adapters and optional RFID credential verification remain future extensions,
not dependencies of the three-month language prototype.

## Host language and build

- Host: Rust, edition 2024, with no runtime crate dependencies.
- Version metadata: [rust-toolchain.toml](rust-toolchain.toml) currently selects
  the moving `stable` channel. Rust 1.98.0 was used for local verification;
  an exact version pin is planned for Step 8 and is not implemented yet.
- Prerequisites: Rust/Cargo and Bash; Python 3 and curl for the shared test harness.
- From the repository root, build the release executable:

```bash
./build.sh
```

The executable is `target/release/cmsc124-interpreter`, invoked by `./run`.
Rebuild after source changes; `./run` does not build automatically. On Windows,
use Git Bash. Node/Prettier configuration is development tooling, not required
to build or run the interpreter.

## Running it

| Command | Current behavior |
| --- | --- |
| `./run` | Starts the program REPL |
| `./run --repl` | Explicit alias for the program REPL |
| `./run --tokenize <file>` | Scans a UTF-8 source file and prints tokens |
| `./run tests/lab0/hello.src` | Executes the CSL program that prints the Lab 0 greeting |
| `./run <file>` | Executes statements; only explicit print statements produce output |
| `./run --parse <file>` | Scans the file, parses expressions, and prints ASTs |
| `./run --eval <file>` | Evaluates expressions and prints one value per line |

Example file invocation:

```bash
./run --tokenize tests/lab1/coverage/categories.csl
```

The default REPL prints `> `, scans and parses one input line, and prints a value or diagnostics.
Each line starts at source line 1 and accepts one expression, print statement,
variable declaration, or complete block. The interpreter retains its environment for the session. A bad line such as `#` reports an error and returns to the
prompt. End input with EOF (Ctrl-D on Unix-like terminals). Multiline strings
must be scanned from files because the REPL does not accumulate input lines.

Clean file scans or parses and normal REPL exit use code 0. Lexically or
syntactically rejected files use 65, with diagnostics on stderr and no stdout.
Missing/unreadable input files or invalid arguments use code 1 through Rust's error return.
Evaluation file runtime errors use exit 70; the evaluation REPL continues after errors.

## File extension

CSL source files use `.csl`, matching `tests/lab1/manifest.json`. The Lab 0
fixture retains its `.src` filename, but contains ordinary CSL source.

### Editor syntax highlighting

The packages in `editors/` associate `.csl` files with CSL. Run the setup
commands from the repository root.

For VS Code, preview the extension in an Extension Development Host:

```sh
code --extensionDevelopmentPath="$PWD/editors/vscode" examples/lab5/sign_in_summary.csl
```

To install it in your regular VS Code profile, build and install the VSIX:

```sh
(cd editors/vscode && npx @vscode/vsce package --out /tmp/csl-language.vsix)
code --install-extension /tmp/csl-language.vsix
```

For Neovim, link the package under the `site/pack/csl/start` subdirectory of
`:echo stdpath('data')` and restart Neovim. On a default Linux installation:

```sh
mkdir -p ~/.local/share/nvim/site/pack/csl/start
ln -s "$PWD/editors/nvim" ~/.local/share/nvim/site/pack/csl/start/csl
```

### Watch declarations

A top-level watch declares a named source, a grouped count over a time window
in seconds, and an inline alert sequence or a named ability.

```csl
watch failedSignIns {
    source "signins";
    count "failed_signin" by "account" within 60 >= 3;
    sequence {
        alert "Review repeated sign-in failures";
    }
}
```

Watch names must be unique in a file. Windows and thresholds must be positive
integers up to 4,294,967,295. A watch file contains only watch and ability declarations.

Replay recorded events from standard input:

```sh
./build.sh
./run examples/failed-signins.csl < examples/signins.jsonl
```

Each nonblank input line is a JSON object with an event `kind`, an integer
`timestamp` in seconds, and an optional `fields` object containing JSON values.
Timestamps must be nondecreasing within each source. You can omit `source` if
all watches use the same source. Otherwise, every event must name a source
declared by a watch. Group keys are nonempty strings, numbers, or booleans,
and keep their JSON type in output. A missing, null, empty-string, or
non-scalar group key contributes no count.

At time `t`, a watch counts matching events after `t - window` through `t`,
separately for each group. Each crossing from below the threshold runs the
sequence, which can emit JSON Lines records. A group can trigger again once enough earlier
events expire. Invalid input reports its line number on stderr and exits with
status 70. Records already written remain available.

### Named abilities

Declare a reusable sequence with `ability`, a `target` string, and a
`require capability` string. A watch can refer to an ability by name with
`sequence reviewSignIns;`, including an ability declared later in the file.
Ability names must be unique.

[The named ability example](examples/review-signins.csl) runs two alerts in
the order they are written.

```sh
./build.sh
./run examples/review-signins.csl --grant local-report report:review < examples/signins.jsonl
```

Repeat `--grant TARGET CAPABILITY` to authorize several pairs. Each referenced
ability needs an exact match for both its target and capability in a single
grant. Replay resolves and checks every named reference before reading events.

In a named ability, `inspect;` emits a summary with the authorized `target`
and the trigger's `rule`, `source`, event `kind`, `group_key`, `timestamp`,
and `count`. The `isolate;` and `execute;` steps emit those same fields
with their respective `step` names and `"simulated": true`. These intents
only write JSON records to stdout. All records follow the sequence's source order.

#### Ranked ability functions

Inside an ability sequence, use `var` to save results and call functions with
ordinary CSL expression syntax. The host supplies `--rank` (default `9`) and
the exact target/capability grant. Lower rank numbers unlock more functions.
For example, Sequence 2 unlocks the sets for Sequences 2 through 9.

| Required rank | Functions |
| --- | --- |
| 9 | `eventKind()`, `eventSource()`, `eventTime()`, `eventField(name)`, `hasField(name)` |
| 8 | `windowCount()`, `groupKey()`, `distinctCount(field)`, `eventRate()`, `thresholdCrossed()` |
| 7 | `alert(message)`, `setSeverity(level)`, `addAlertTag(tag)`, `deduplicateAlert(key)`, `setCooldown(seconds)` |
| 6 | `inspect()`, `triggerSummary()`, `matchedEvents()`, `eventTimeline()`, `exportReport()` |
| 5 | `runAbility(name)`, `abilityExists(name)`, `abilityInputs(name)`, `validateAbility(name)`, `previewAbility(name)` |
| 4 | `sameAccount(a, b)`, `sameHost(a, b)`, `occurredBefore(a, b)`, `timeBetween(a, b)`, `correlateBy(field)` |
| 3 | `targetInfo()`, `isolate()`, `previewImpact()`, `recordContainmentReason(reason)`, `cancelContainmentIntent(id)` |
| 2 | `listApprovedResponses()`, `previewResponse(name)`, `execute()`, `responseResult(id)`, `cancelResponseIntent(id)` |
| 1 | `openIncident()`, `attachEvidence(id, evidence)`, `requestReview(id)`, `escalateIncident(id)`, `closeIncident(id)` |
| 0 | `listGrants(target)`, `reviewPolicy()`, `simulatePolicyChange(change)`, `applyApprovedPolicy(changeId)`, `auditDecision(id)` |

The event accessors read the event that triggered the sequence. `eventField(name)`
returns `nil` for a missing or null field. `hasField(name)` returns true for
a present field, including one with a null value. Window measurements use the
current group's matches. `distinctCount(field)` counts distinct non-null JSON
values, and `eventRate()` divides the match count by the declared window length
in seconds. `thresholdCrossed()` is true in the ability because the replay only
starts a sequence on a crossing.

Set severity, tags, and suppression options before calling `alert(message)`.
They apply to subsequent alerts in that ability invocation, including
`alert "message";` steps. `alert(message)` returns the emitted record, or `nil`
if suppressed. Tags appear once each, in the order they were added. By
default each alert emits a record. An explicit deduplication key applies
per watch for the replay session. With a cooldown, the key can emit again once
that many event-time seconds have elapsed since its last emitted alert.
A cooldown without a key applies per watch, typed group, and message.
`setCooldown(seconds)` accepts whole seconds from 0 to 4,294,967,295.

`correlateBy(field)` matches the triggering event's field value against the
latest threshold crossing per watch for that exact value, including inline
watches and the current watch. It returns event objects with a `rule` field,
ordered by replay input line and then by watch name for ties. Crossings on the
current input line are available together. A missing or null field returns an
empty list. The pair functions also accept events from `matchedEvents()`.
`sameAccount` and `sameHost` require matching non-null fields,
`occurredBefore` compares timestamps strictly, and `timeBetween` returns
the absolute difference in seconds.

The summary identifies the rule, source, group, trigger time, count, and
authorized target. Both event functions return the current group's matches in
timestamp order. `inspect()` and `exportReport()` also emit JSON Lines records.
Use `get(value, key)` for an object or `get(value, index)` for a zero-based list.
Both return `nil` for an absent key or index.

For each authorized target, a local `--policy <file>` may supply metadata,
containment impact, and response descriptions. A response definition is a list
of text steps. The `default_response` must name one of those definitions for
`execute()` to create its simulation record. Initial ability grants come from `--grant`.

```json
{
  "targets": {
    "workstation": {
      "metadata": { "label": "Workstation" },
      "containment_impact": { "network": "simulated" },
      "responses": { "review": ["Record for review"] },
      "default_response": "review"
    }
  }
}
```

`runAbility(name)` runs the named ability in a fresh scope with the current
trigger and matches. The called ability needs its own exact target and
capability grant. Recursive calls and nesting beyond 32 active abilities
produce runtime errors. `abilityExists(name)` checks the declaration.
`abilityInputs(name)` returns its name, target, and required capability.
`validateAbility(name)` checks whether the declaration exists and has its grant.
`previewAbility(name)` returns the declared steps in order and reports whether
the ability currently has its grant. Unknown names return `false` for existence
and validation checks and `nil` for metadata and previews.

`listGrants(target)` returns the target's current capabilities.
`reviewPolicy()` returns the effective rank and grants and the pending approved
change IDs. `simulatePolicyChange(change)` accepts a data object or JSON text,
such as a proposal supplied in a recorded event field. The proposal has the
same fields as each entry in `approved_changes` below. The result shows whether
the exact grant would exist before and after the change and lists the declared
abilities whose access would change.

```json
{
  "approved_changes": {
    "enable-review": {
      "action": "grant",
      "target": "workstation",
      "capability": "report:review"
    }
  }
}
```

The host supplies approved changes in the `--policy` file. A change can
`grant` or `revoke` a single target/capability pair. To apply it, the active
ability needs its own grant and a `policy:apply` grant for its target.
`applyApprovedPolicy(changeId)` consumes the pending ID, returns the effect,
and emits a `policy_change` record. Changes last for the current replay and
take effect for later steps and watch triggers. Rank comes from `--rank`.

`auditDecision(id)` reads a recorded authorization decision by its positive
numeric ID, or returns `nil` if the ID is missing. A decision includes the
operation, rank, context, outcome, and reason. Decisions for nested execution,
ability validation, policy application, and runtime authorization denials also
appear in the replay stream as `authorization_decision` records.

`isolate()`, `execute()`, and `openIncident()` return local IDs. The records
live for the replay session and are accessible to authorized abilities for
the same target. A missing or out-of-scope response lookup returns `nil`.
Cancellation and incident update functions return whether they changed a record.
Incident review moves from open to in review. Escalation can follow either
state, and any active incident can be closed. A containment reason applies to
the current trigger and updates its latest pending containment intent.

The bare steps `inspect;`, `isolate;`, and `execute;` use the ability's
grant and emit summaries or simulation records. The ranked calls
`isolate()` and `execute()` also create session-local intents with IDs.

Run the ranked replay fixture with both targets authorized:

```sh
./build.sh
./run tests/watch/ranked.csl --rank 1 --policy tests/watch/ranked_policy.json \
  --grant workstation report:review --grant other report:review \
  < tests/watch/ranked_events.jsonl
```

## Lexical structure

Scanning is handwritten, character by character, without regular expressions.
Patterns below describe the grammar; they are not regex-based implementation.
All token categories are defined in [src/token.rs](src/token.rs); scanning is in
[src/scanner.rs](src/scanner.rs).

### Keywords

The words below are recognized now. Their purposes describe intended semantics;
`print` and `var` execute statements; `true`, `false`, and `nil` are literals.
See [Watch declarations](#watch-declarations) for the domain-specific form
currently accepted by the parser.

| Lexeme   | Token Type | Purpose                           |
| -------- | ---------- | --------------------------------- |
| `and`    | `AND`      | Logical conjunction               |
| `class`  | `CLASS`    | Declares a class                  |
| `else`   | `ELSE`     | Runs an alternate branch          |
| `false`  | `FALSE`    | Boolean false value               |
| `for`    | `FOR`      | Starts a `for` loop               |
| `fun`    | `FUN`      | Declares a function               |
| `if`     | `IF`       | Starts a conditional branch       |
| `nil`    | `NIL`      | Represents the absence of a value |
| `or`     | `OR`       | Logical disjunction               |
| `print`  | `PRINT`    | Prints a value                    |
| `return` | `RETURN`   | Returns from a function           |
| `super`  | `SUPER`    | Accesses a superclass method      |
| `this`   | `THIS`     | Refers to the current instance    |
| `true`   | `TRUE`     | Boolean true value                |
| `var`    | `VAR`      | Declares a variable               |
| `while`  | `WHILE`    | Starts a `while` loop             |
| `watch` | `WATCH` | declares an event-monitoring rule |
| `ability` | `ABILITY` | declares a named ability |
| `target` | `TARGET` | specifies the target of an ability |
| `source` | `SOURCE` | specifies an event or log source |
| `sequence` | `SEQUENCE` | groups operation steps |
| `require` | `REQUIRE` | declares a required capability |
| `capability` | `CAPABILITY` | introduces a capability reference |
| `count` | `COUNT` | counts matching events |
| `by` | `BY` | groups events by a field |
| `within` | `WITHIN` | sets a query time window |
| `alert` | `ALERT` | raises an alert |
| `inspect` | `INSPECT` | requests an inspection of an approved target |
| `isolate` | `ISOLATE` | requests isolation of an approved target |
| `execute` | `EXECUTE` | requests execution of declared, authorized operations |

### Operators

The scanner emits operator tokens; the parser applies the precedence and
associativity below. Levels increase from equality (1) to unary (5); literals
and grouping are primary expressions. `or` and `and` sit below equality, and
assignment sits below both. A call's `(` binds tighter than unary operators,
so `-f(1)` negates the call's result.

| Operator | Token type | Category | Operands | Associativity | Precedence |
| --- | --- | --- | --- | --- | --- |
| `+` | `PLUS` | Arithmetic addition | Binary | Left | 3 |
| `-` | `MINUS` | Subtraction / negation | Binary / unary | Left / right | 3 / 5 |
| `*` | `STAR` | Arithmetic multiplication | Binary | Left | 4 |
| `/` | `SLASH` | Arithmetic division | Binary | Left | 4 |
| `=` | `EQUAL` | Assignment | Binary | Deferred | Deferred |
| `==` | `EQUAL_EQUAL` | Equality | Binary | Left | 1 |
| `!=` | `BANG_EQUAL` | Inequality | Binary | Left | 1 |
| `<` | `LESS` | Comparison | Binary | Left | 2 |
| `<=` | `LESS_EQUAL` | Comparison | Binary | Left | 2 |
| `>` | `GREATER` | Comparison | Binary | Left | 2 |
| `>=` | `GREATER_EQUAL` | Comparison | Binary | Left | 2 |
| `!` | `BANG` | Logical negation | Unary | Right | 5 |
| `and` | `AND` | Logical conjunction (short-circuit) | Binary | Left | Below 1, above `or` |
| `or` | `OR` | Logical disjunction (short-circuit) | Binary | Left | Below `and` |

Longest valid matches win: `!=` emits one `BANG_EQUAL`, and `===` emits
`EQUAL_EQUAL` followed by `EQUAL`. A single `/` is an operator unless followed
by another slash beginning a comment.

Punctuation and single-character vocabulary (meanings beyond tokenization are
reserved for later stages):

## Cyber Sequence Language (CSL)

Cyber Sequence Language (CSL) is the proposed domain language for describing
authorized monitoring and response sequences. A CSL rule can identify an event
source, group or count matching events in a time window, state the capability
it needs, and describe the sequence that should produce an alert or an
inspection result. The interpreter currently tokenizes CSL source and parses
the expression grammar above; CSL rule parsing, validation, and execution
are still planned work.

CSL also has an optional hardware-verification component. An RFID reader can
act as a credential access device (CAD): before a protected rule or response is
accepted, it reads an enrolled RFID credential and passes its verification
result to CSL. This is intended only for authorized users, enrolled credentials,
and approved systems. The language should receive a simple verification result,
such as an authorized credential identity or a rejection, rather than expose
raw RFID access to every rule.

### Planned CSL features

* Event and log-source monitoring with `watch` and `source`.
* Rule inputs that identify a `target`, a `require`d capability, and an
  `ability` or `sequence` to run.
* Event aggregation with `count`, `by`, and `within`.
* Alerting and controlled response intents with `alert`, `inspect`, `isolate`,
  and `execute`.
* Optional RFID/CAD authorization verification before protected operations.

### CSL keyword trackerz  

The checked items are recognized by the current scanner. They still need parser
rules and runtime behavior before they become usable CSL statements.

- [x] `watch` (`WATCH`) — declares an event-monitoring rule.
- [x] `ability` (`ABILITY`) — declares a named ability.
- [x] `target` (`TARGET`) — specifies the target of an ability.
- [x] `source` (`SOURCE`) — specifies an event or log source.
- [x] `sequence` (`SEQUENCE`) — groups operation steps.
- [x] `require` (`REQUIRE`) — declares a required capability.
- [x] `capability` (`CAPABILITY`) — introduces a capability reference.
- [x] `count` (`COUNT`) — counts matching events.
- [x] `by` (`BY`) — groups events by a field.
- [x] `within` (`WITHIN`) — sets a query time window.
- [x] `alert` (`ALERT`) — raises an alert.
- [x] `inspect` (`INSPECT`) — requests an inspection of an approved target.
- [x] `isolate` (`ISOLATE`) — requests isolation of an approved target.
- [x] `execute` (`EXECUTE`) — requests execution of declared, authorized operations.

### CSL implementation checklist

- [x] Add CSL keyword token types and scanner recognition.
- [x] Recognize the `@` token and parse declaration annotations (`@doc`, `@deprecated`).
  Resource references such as `@auth_logs` remain unsupported.
- [ ] Define the CSL grammar and abstract syntax tree for rules, sources,
  capabilities, and sequences.
- [ ] Parse CSL statements and report source locations for invalid syntax.
- [ ] Validate targets, required capabilities, and allowed operations before
  evaluation.
- [ ] Implement event-source adapters and deterministic `count`, `by`, and
  `within` evaluation.
- [ ] Implement alerts and simulated `inspect`, `isolate`, and `execute`
  results for development and testing.
- [ ] Define an RFID/CAD adapter that provides only an authorization result to
  the runtime, with enrolled-credential and audit requirements.
- [ ] Add unit and integration tests for CSL tokenization, parsing,
  authorization, and rejected operations.

### End-of-input token

| Lexeme        | Token Type | Purpose                           |
| ------------- | ---------- | --------------------------------- |
| End of source | `EOF`      | Marks the end of the token stream |

## Language Design Decisions

### Agreed lexical rules

These rules describe the scanner unless a row is explicitly marked pending.
Token sequences below omit the final `EOF` for brevity. The grammar patterns
are documentation, not regular expressions used by the implementation.

| Area | Rule and concrete example | Implementation status |
| --- | --- | --- |
| Number | `42`, `3.14`; `[0-9]+(\.[0-9]+)?` | `NUMBER` with finite `f64` value |
| String | `"hello"`, `""`, or quoted multiline text | `STRING` with contents excluding quotes |
| Boolean | `true`, `false` | Keyword tokens; the parser creates Boolean AST literals |
| Nil | `nil` | Keyword token; the parser creates a null AST literal |

Numbers use floating-point rounding; tiny values may round to zero. Conversion
failure or overflow to infinity is rejected. A number consisting of 400 `9`
digits is an example rejection. Exact decimal arithmetic, arbitrary precision,
and exponent notation are not supported as numeric literal forms.

The decimal point belongs to a number only if a digit follows it:

| Input | Tokens (excluding EOF) |
| --- | --- |
| `.5` | `DOT NUMBER(5)` |
| `3.` | `NUMBER(3) DOT` |
| `3.toString` | `NUMBER(3) DOT IDENTIFIER(toString)` |
| `-2` | `MINUS NUMBER(2)` |
| `123event` | `NUMBER(123) IDENTIFIER(event)`; no lexical error |

Strings allow actual newlines and Unicode contents. There is **no source escape
processing**: `"a\nb"` holds four characters (`a`, backslash, `n`, `b`), and a
backslash does not protect a following quote. A multiline string's token reports
its opening line; following tokens reflect newlines consumed within the string.

### Identifiers

The pattern is `[A-Za-z_][A-Za-z0-9_]*`: start with an ASCII letter or underscore,
then use ASCII letters, digits, or underscores. Names are case-sensitive.
`_host2`, `event123`, and `MyVariable` are identifiers. No explicit length limit
is imposed, beyond available resources.

The whole name is scanned before keyword lookup: `if` is reserved, while `iffy`
and `If` are identifiers. `user-name` is two identifiers separated by `MINUS`;
`123event` is the numeric/name sequence shown above. Neither is one identifier.

### Comments

`//` discards the remainder of a line, including a comment ending at EOF without
a newline. It may follow code: `x // note` retains only the identifier before
EOF. Inside strings, `"//"` and `"/* text */"` remain text. Block comments,
nested comments, and docstring comment syntax are not supported.

Lab 1 uses sidecars, so it does not need inline expectation comments. Its manifest
omits `comment_prefix`; if later labs use inline mode, their prefix should be `//`.

## Whitespace and termination

Spaces, tabs, CR, and LF outside strings emit no tokens. LF increments the source
line; CR is ignored, so CRLF counts once. Blank lines still advance positions.
Whitespace inside a string is retained. Empty input emits only `EOF` on line 1;
EOF has an empty lexeme and no literal.

The statement terminator is `;`, blocks use `{}`, grouping/calls use
`()`, and `[]` is reserved for arrays/indexing. `{ print x; }` parses as a block;
`items[0]` only tokenizes today. Newlines do not terminate statements
at the scanner level. `@auth_logs` emits `AT IDENTIFIER(auth_logs)` without doing
resource lookup.

## Token output format

The format is deterministic and follows source order:

```text
Token(type=STRING, lexeme="hello", literal=hello, line=1)
```

`type` is the uppercase token category; `lexeme` preserves original spelling;
`literal` holds a parsed number/string or prints `null` if absent; `line` is
one-based. Number values use Rust `f64` display, so `3.0` has lexeme `3.0` and
literal `3`. `true`, `false`, and `nil` currently print `literal=null`.

Backslash, LF, CR, and tab are displayed as `\\`, `\n`, `\r`, and `\t` in
lexemes and string literals. Other characters, including quotes, remain unchanged.
This is display escaping only; stored values and source syntax are unchanged.
An actual newline in `a` followed by `b` prints as:

```text
Token(type=STRING, lexeme="a\nb", literal=a\nb, line=1)
```

Literal backslash-plus-`n` instead prints as:

```text
Token(type=STRING, lexeme="a\\nb", literal=a\\nb, line=1)
```

Every successful scan ends with exactly one `EOF`. Files ending with LF place
EOF on the next line; a final newline is therefore significant to token positions.
This output contract is frozen for Lab 1; format changes are recorded below.

## Parser implementation

The [expression grammar](#grammar) is implemented in `src/parser.rs` and
integrated through `src/main.rs`. It validates expression syntax and builds
the AST nodes in `src/expr.rs`. Script parsing builds print and expression
statements in `src/stmt.rs`; CSL rule grammars remain deferred.

## Parse output format

The AST printer uses postfix notation (operands before operators), as documented in the
[expression grammar](#grammar). `--parse` files print one AST per expression
after the whole file parses successfully; the `--parse` REPL prints one AST per
successful entry.

## Semantics

These decisions are frozen for Lab 3. The evaluator in `src/evaluator.rs`,
the value type in `src/value.rs`, and the fixtures in `tests/lab3/` must agree
with every rule below.

### Value representation

CSL is dynamically typed, but every Rust variable has one static type. Runtime
values therefore use a tagged union, the Rust enum `Value` in `src/value.rs`:

```rust
pub enum Value { Number(f64), String(String), Boolean(bool), Nil, Callable(Rc<dyn Callable>) }
```

Lab 5 adds `Callable`: every function value is a shared pointer to something
implementing the `Callable` trait in `src/function.rs`. User functions are one
implementation; native functions are the other.

- **Uniform storage:** every evaluator function returns `Value`, whatever the
  CSL type turns out to be.
- **Runtime interrogation:** `match` reads the tag, and the compiler rejects a
  match that forgets a variant.
- **Conversion:** a host `f64` goes in with `Value::Number(x)` and comes out by
  matching `Value::Number(x)`; arithmetic happens on the host `f64`.

We rejected `Box<dyn Any>` with downcasting. It rebuilds Java's `Object`
approach and loses exhaustiveness checking. Strings are owned `String`s compared
by content, so `"ab" == "ab"` is `true`; there is no reference identity to get
wrong.

### Value printing

`./run --eval <file>` evaluates semicolon-separated expressions and prints one
value per line. The REPL prints with the same `Display` implementation, so the
two modes cannot format differently. `--parse` still prints ASTs.

| Value | Prints as | Example |
| --- | --- | --- |
| Integral number | No trailing `.0` | `2 + 3` → `5` |
| Fractional number | Shortest round-trip form | `7 / 2` → `3.5`, `0.1 + 0.2` → `0.30000000000000004` |
| Negative zero | `-0` (IEEE 754 sign kept) | `-0` → `-0` |
| String | Contents, no quotes | `"hi" + " there"` → `hi there` |
| Boolean | `true` / `false` | `1 < 2` → `true` |
| Nil | `nil` | `nil` → `nil` |
| Function | `<fn name>` | `fun f() {}` then `f` → `<fn f>` |

Large integral numbers print every digit (`1000000 * 1000000` →
`1000000000000`); there is no exponent notation. Script `print` statements
use this same value formatting.

### Truthiness

`false` and `nil` are falsey. **Every other value is truthy**, including `0`,
`-1`, and the empty string `""`. This is the Lox rule. It needs one check and
no per-type exceptions, so `!0` is `false` and `!!""` is `true`. The rule
lives in one function, `Value::is_truthy`, which Lab 5 `if`, `while`, and
`for` conditions reuse. `tests/lab3/truthiness.csl` is the executable form of this rule.

### Operators

| Operator | Operands | Result | Otherwise |
| --- | --- | --- | --- |
| `-x` | number | negated number | `Operand must be a number.` |
| `!x` | any value | `!is_truthy(x)` | never fails |
| `+` | two numbers / two strings | sum / concatenation | `Operands must be two numbers or two strings.` |
| `-` `*` `/` | two numbers | number | `Operands must be numbers.` |
| `<` `<=` `>` `>=` | two numbers | boolean | `Operands must be numbers.` |
| `==` `!=` | any pair | boolean | never fails |

- **`+` with strings:** two strings concatenate (`"a" + "b"` → `ab`). Mixing
  a string with anything else is a runtime error (`"a" + 1`). There is no
  implicit conversion, so a typo does not silently produce `"a1"`.
- **Equality:** values of different variants are unequal, never an error.
  `1 == "1"`, `0 == false`, and `nil == false` are all `false`; `1 == 1.0`
  and `0 == -0` are `true`.
- **Comparison** only orders numbers. Strings and booleans cannot be compared
  with `<`.
- **Evaluation order:** operands evaluate **left to right**, and a node
  evaluates its children before itself (post-order). This is invisible while
  expressions have no side effects, but it is fixed now so that
  `print f() + g();` in Lab 5 always runs `f` first.

### Division by zero and overflow

Dividing by zero (`1 / 0`, `0 / 0`) is a **runtime error**:
`Division by zero.`, exit 70. IEEE 754 would give `Infinity` or `NaN`. We
reject that because a script that divides by zero almost always has a bug, and
CSL rule counts and rates should fail loudly rather than carry `Infinity`
forward. For the same reason, an arithmetic result that overflows to infinity
(`1e308 * 10` written out in full) reports `Numeric result is not finite.`
Every number CSL prints is finite, and `NaN` can never be produced.

### Runtime errors and exit codes

Runtime errors are reported on stderr with the operator or name's line and lexeme,
using the token stored on each AST node:

```text
[line 1] Runtime error at '/': Division by zero.
```

The evaluator returns `Result<Value, RuntimeError>`, and `?` unwinds to one
place. File mode prints the error and exits **70**. The REPL prints it and
shows the next prompt. Values printed before the failing expression stay
printed.

| Outcome | Exit code |
| --- | --- |
| File evaluated successfully | 0 |
| Scanner or parser rejected the file (nothing evaluated, stdout empty) | 65 |
| File parsed, then hit a runtime error | 70 |
| Missing file or bad arguments | 1 |

Interpreter bugs aside, no CSL input should make the host panic or print a
Rust stack trace.

### Scope and bindings

CSL is imperative with mutable, dynamically typed bindings and lexical block
scope. Each `{ ... }` creates an environment linked to its enclosing scope.
Declarations always define in the current scope; reads and assignments search
from the current scope outward and select the nearest matching name. Assignment
updates that binding and never creates a new name. A local declaration shadows
an outer binding without replacing it. Exiting the block exposes the outer
binding again. Same-scope redeclaration replaces the previous value, at both
global and block scope.

`var x = 1;` evaluates the initializer before installing the binding; `var x;`
stores `nil`. An initializer may read a previous binding of the same name,
including an outer one: `var x = x + 1;` uses the nearest existing `x`. Without
one, `var x = x;` fails. A failed initializer does not install or replace its
binding; completed assignment effects inside the initializer remain.

Lookup and assignment to an undefined name produce `Undefined variable 'x'.`
at runtime (file exit 70). The right side is evaluated before assignment, and
assignment returns its value. Values and their types may change. Binary operands
still evaluate left before right. Errors stop the current input or file without
rolling back earlier assignments or printed output.

A name becomes visible and binds to storage and a value when its declaration
executes, after its initializer succeeds. Type and value bindings occur at
runtime. Global storage lasts for the file execution or REPL session; local
storage lasts for that block's execution. Local storage is stack-dynamic in the
guest language: a declaration creates storage, and block exit releases it, even
though the Rust maps and enclosing links use heap allocation. There are no explicit
allocation operations. Lab 5 closures extend this lifetime rule: a scope that a
function captured lives as long as that function value does (see
[Control flow and functions](#control-flow-and-functions)).

Every block restores its enclosing environment on success or a runtime error,
including errors inside nested blocks. The REPL can then read its session
bindings and declare new globals. Assignments to enclosing bindings completed
before the error remain visible. File expression statements discard their
values; only `print` writes output. REPL bare expressions echo values, while
expressions inside a block stay silent unless printed.

### Control flow and functions

CSL takes the imperative route: statements, mutable variables, and loops.

- **Conditionals:** `if (cond) a else b` evaluates `cond` once, applies the
  truthiness rule above, and executes only the selected branch. Without an
  `else`, a falsey condition does nothing and execution continues. `if` is a
  statement, so it produces no value.
- **`while`:** the condition is evaluated before every pass, so a falsey
  start runs the body zero times. A braced body is a block, so each pass
  starts with fresh locals that disappear at the end of the pass.
- **`for`:** desugared in the parser, so the evaluator has one loop. The loop
  `for (init; cond; incr) body` becomes
  `{ init; while (cond) { body; incr; } }`. All three clauses are optional. A
  missing condition is `true`, so `for (;;)` runs until a runtime error stops
  it. The outer block keeps a `var` loop variable from leaking into the
  enclosing scope. Every iteration shares that single loop variable, like
  JavaScript's `var` and unlike its `let`. This becomes visible only when
  closures arrive.
- **Errors:** a runtime error in a condition or body stops the program (file
  exit 70). Every block still restores its enclosing scope, so the REPL keeps
  working after a failing loop.

- **Logical operators:** `and` and `or` short-circuit. `a and b` evaluates `b`
  only when `a` is truthy; `a or b` evaluates `b` only when `a` is falsey. The
  result is the operand that decided it, not a strict boolean, so
  `nil or "default"` is `default`, `1 and 2` is `2`, and `0 or 1` is `0`
  (zero is truthy). We chose operand results so `or` can supply defaults; use
  `!!x` for a strict boolean. `if` and `while` conditions only use truthiness,
  so they behave the same either way.
- **Function declarations:** `fun name(params) { body }` creates a function
  value and binds it to `name` in the current scope, like `var`. A function
  declared in a block is local to that block. Functions print as `<fn name>`,
  are truthy, and compare by identity: `f == f` is `true`, but two separate
  declarations are never equal even with identical text.
- **Calls:** the callee evaluates first, then the arguments left to right, all
  in the caller's scope. Then the call checks, in one place for every kind of
  callable, that the callee is a function (`Can only call functions.`) and that
  the argument count matches (`Expected 2 arguments but got 1.`). Both are
  runtime errors reported at the closing `)`, exit 70. Arguments are values:
  assigning to a parameter never changes the caller's variable.
- **Call scope (lexical):** each call creates a fresh scope, defines the
  parameters there, and runs the body in it. That scope's parent is the scope
  where the function was *declared*, not where it was *called*. So in
  `tests/lab5/fun_lexical_scope.csl`, `greet` prints `Hello` even when `rude`
  calls it after declaring its own local `greeting`. Dynamic scope would print
  `Go away`. Because a function's own name is bound in the scope it captures,
  it can call itself, and two functions in one scope can call each other in
  either order: names are looked up when the call runs. The fresh scope per
  call means recursive calls never share parameters or locals. The caller's
  scope is restored on normal completion, early return, and runtime error.
- **Results:** `return expression;` evaluates the expression and ends the
  current function, even inside blocks, branches, or loops. Bare `return;`
  and reaching the end both produce `nil`. A return outside a function is a
  static error (file exit 65). Use `print` to display a result in a file.
  The program REPL also echoes a call entered as an expression.
- **Closures (capture):** a function value holds a shared reference to the
  scope it was declared in (`Rc<RefCell<Environment>>`). That scope stays
  alive as long as the function value does, even after the block or call that
  created it has ended. Closures capture bindings, not snapshots: two
  functions made in the same call share their variables, and a closure sees
  later assignments to them. Each factory call makes a fresh scope, so two
  counters from one factory keep separate state. A function can escape by
  assignment or by being returned. In `tests/lab5/closure_returned_counter.csl`,
  `makeCounter()` returns its inner function, and the caller passes that
  function as an argument and invokes it.
- **Loop capture:** a `for` loop variable is one binding shared by every
  iteration, so closures made in different iterations all see its final value.
  A `var` declared inside a braced loop body is fresh on every pass, so copying
  the loop value into it gives each closure its own binding
  (`tests/lab5/closure_loop_capture.csl`).

Known limitations:

- There is no `break` or `continue`, and an infinite loop runs until the
  process is killed.
- The interpreter allows up to 128 active calls. The next call produces
  a CSL runtime error (file exit 70). The REPL can continue after this error.
- A function stored in the scope it captures forms a reference cycle
  (scope → function → scope). Reference counting cannot free such a cycle, so
  that memory is released only when the process exits. This does not change
  program behavior.

## Native functions

The interpreter defines these functions in the global scope before the
program or REPL runs. Natives and user functions share the same callability
and arity checks.

| Name | Arity | Return type | Behavior |
| --- | --- | --- | --- |
| `len(text)` | 1 | number | Counts Unicode scalar values in a string. A different argument type produces a runtime error. |
| `typeOf(value)` | 1 | string | Returns `"number"`, `"string"`, `"boolean"`, `"nil"`, or `"function"`. |

See [ranked ability functions](#ranked-ability-functions) for natives available
inside named replay abilities.

## Errors and diagnostics

| Condition | Diagnostic example | File exit code |
| --- | --- | --- |
| `./run --tokenize tests/lab1/coverage/categories.csl` | Prints tokens | Preserve |
| `./run --repl` | Accepts one expression, print statement, declaration, or complete block per line; errors return the prompt | Implemented |
| `./run` | Starts the program REPL | Implemented |
| `./run tests/lab0/hello.src` | Executes a CSL print statement | Same Lab 0 output |
| Rust toolchain | `stable` in `rust-toolchain.toml` | **Step 8:** pin audited version `1.98.0` |

CSL source uses `.csl`; the `.src` Lab 0 fixture is also interpreted as CSL.
The default REPL satisfies the no-argument interface while keeping the
earlier Lab 0 harness invocation working.

### Intended syntax and deferred semantics

CSL is intended to be dynamically typed. Rust's static types describe the scanner
and parser implementation, not an implemented CSL type system. For example,
`var x = 1;` creates a global variable in script mode and the program REPL.
Expression modes accept variable reads and assignment, but no declarations.

* `{}` delimits lexical blocks, as in `{ print x; }`.
* `[]` is reserved for arrays/indexing, as in `items[0]`.
* `;` terminates statements, as in `print 42;`.
* `()` groups expressions such as `(1 + 2)` and calls functions, as in
  `greet("Ana")`.
* `if`, `else`, `while`, `for`, `and`, `or`, and `fun` execute as described
  above. `return` ends the current function and supplies its result.

Explicit punctuation avoids indentation-sensitive scanning. Whole-name keyword
lookup keeps identifiers such as `variable` usable. Raw strings and line comments
keep the scanner small enough to explain and test. Finite numeric values
and escaped token records are now implemented.

The Lab 1 scope is the scanner, diagnostics, tests, and documentation. Lab 2 adds
expression parsing, operator precedence, AST printing, and parser diagnostics.
Expression runtime values, evaluation, print statements, and expression
statements, variables, assignment, and nested blocks are implemented. CSL rule evaluation and
RFID/CAD integration remain future work. Recognizing `watch` or `inspect` does not implement monitoring or
inspection.

## File Structure

| File name        | Purpose                                                                   |
| ---------------- | ------------------------------------------------------------------------- |
| `src/token.rs`   | Defines `TokenType`, `Literal`, and `Token`                               |
| `src/scanner.rs` | Reads the raw source code character by character and turns it into tokens |
| `src/environment.rs` | Stores local bindings and enclosing scopes; resolves lookup and assignment |
| `src/value.rs` | Defines runtime values, truthiness, and value printing |
| `src/function.rs` | Defines the `Callable` trait and user functions with their captured scope |
| `src/evaluator.rs` | Evaluates expression trees, executes statements, and reports runtime errors |
| `src/expr.rs` | Defines expression AST nodes and their printed representation |
| `src/parser.rs` | Parses expressions and programs; recovers at statement and block boundaries |
| `src/stmt.rs` | Defines blocks, declarations, print, expression, `if`, `while`, and function statements |
| `src/repl.rs` | Keeps session bindings across input lines and errors |
| `src/main.rs` | Dispatches script execution, earlier flags, and the REPL |
| `tests/lab2/` | Parser fixtures with inline AST and diagnostic expectations |
| `tests/lab3/` | Evaluator fixtures with inline value and error expectations |
| `tests/lab4/` | Script fixtures with inline output, silence, and error expectations |
| `tests/lab5/` | Fixtures for conditionals, loops, logical operators, functions, closures, and errors |
| `tests/cli.rs` | Checks CLI output, diagnostics, exit status, and REPL recovery |
| `tests/cli_tests.rs` | Checks scanner regressions and default REPL compatibility |
