# minitest fixtures: provenance of the failed-test scenarios

Runner: ruby 3.3.8, minitest 5.20.0 (`ruby -e 'require "minitest"; puts Minitest::VERSION'`), linux/amd64, plan-time capture at commit 3d7d3271f. The pre-existing scenarios are captured (same versions) and unchanged.

Fixture project: `project/` (`test/fixture_test.rb` is the project of `TESTS.md`). Each command runs from `project/`. The sources are stored with `.txt` appended to each file name (`test_multi.py.txt`, `multi.test.js.txt`), so that no test runner started anywhere above them collects them or leaves build products beside them: a bare `pytest` at the repository root once compiled the Python sources of this plan's bundle into an ignored cache directory. To run a command of the table, copy `project/` to a scratch directory outside the repository, drop the `.txt` suffix there and run from the copy; never run a runner inside the repository's fixture directories.

## Captured rows

| Scenario | Type | Runner | Command | Scrubbed | Failure form |
| --- | --- | --- | --- | --- | --- |
| `failed/error` | captured | ruby 3.3.8, minitest 5.20.0 | `ruby -Itest test/error_test.rb` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | error outside an assertion |
| `failed/multi` | captured | ruby 3.3.8, minitest 5.20.0 | `ruby -Itest test/multi_test.rb` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | several failures in one run |
| `failed/nested` | captured | ruby 3.3.8, minitest 5.20.0 | `ruby -Itest test/nested_test.rb` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | nested or grouped test |
| `failed/pattern` | captured | ruby 3.3.8, minitest 5.20.0 | `ruby -Itest test/names_test.rb` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | name with spaces and pattern characters |
| `failed/verbose` | captured | ruby 3.3.8, minitest 5.20.0 | `ruby -Itest test/multi_test.rb -v` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | verbose reporter |
| `failed/load-error` | captured | ruby 3.3.8, minitest 5.20.0 | `ruby -Itest test/broken_test.rb` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | load or syntax failure (parser returns None) |
| `failed/selected-multi` | captured | ruby 3.3.8, minitest 5.20.0 | `ruby -Itest test/multi_test.rb -n '/^(?:MultiTest#test_two_fails\|MultiTest#test_five_raises)$/'` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-multi) |
| `failed/selected-pattern` | captured | ruby 3.3.8, minitest 5.20.0 | see `failed/selected-pattern` below (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-pattern) |
| `failed/selected-spec` | captured | ruby 3.3.8, minitest 5.20.0 | `ruby -Itest test/nested_test.rb -n '/^(?:Widget::when nested#test_0001_also fails\|Widget#test_0001_rejects an invalid value)$/'` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-spec) |
| `failed/selected-spec-pattern` | captured | ruby 3.3.8, minitest 5.20.0 | see `failed/selected-spec-pattern` below (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-spec-pattern) |
| `failed/selected-method-only` | captured | ruby 3.3.8, minitest 5.20.0 | `ruby -Itest test/multi_test.rb -n '/^test_two_fails$/'` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-method-only) |

Commands holding a `|`, which a table cell cannot show unchanged:

`failed/selected-pattern`:

```sh
ruby -Itest test/names_test.rb -n '/^NamesTest#test_adds \(2 \+ 2\) \[x\] \$1 \^a\\|b\.c\*$/'
```

`failed/selected-spec-pattern`:

```sh
ruby -Itest test/names_test.rb -n '/^Names \(spec\)#test_0001_adds \(2 \+ 2\) \[x\] \$1 \^a\\|b\.c\* and has "quotes"$/'
```

## Uncovered forms

- `rake test` and `rails test`: not captured; `failed_only_argv` returns None for both.
- Parallel (`parallelize_me!`) output: not captured.
- `Minitest::Reporters` and other plug-in reporters: not captured; the parser returns None where the failure header is absent.
- An interrupted run: minitest 5.20.0 writes `Interrupted. Exiting...` to stderr and prints a trailer for what ran (observed 2026-12-22, not shipped as a file); the parser returns None.
