# Failed Test Parsers

> Partial runs read as complete

## Failed-Test Parsers Accepted Partial Runs

**What happened:** first-round parsers named failed tests whose count agreed with the runner's, on runs that had died midway or that reported failures outside that count (node `hookFailed`, rspec errors outside examples, bun `N error`, named mocha hooks), and missed bundled or abbreviated early-stop flags.

**Why:** the agreeing count was taken as proof the run reached its end; recorded runs held none of the other forms; briefs listed refused flags in one spelling.

**Prevention:** a parser requires the runner's end-of-run marker, enumerates the runner's other failure counters and every option-parser spelling of each refused flag, and is tested on multi-module output.

**Fix:** `testrun/accounting.rs` and the adapters' `names_every_failure` ([adapters](../architecture/test-runner-adapters.md#writing-a-parser)).
