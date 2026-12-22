# Pest fixture scenarios

The sample suite has `alpha passes` and `gamma passes` in `tests/Unit/ExampleTest.php`, and `beta fails` in `tests/Feature/ExampleTest.php`. The filtered scenarios use `--filter` with the declaring file. `no-match` uses a filter that selects no test.

## Failure forms (failed/)

- `failed/one-fail.multi`: command `vendor/bin/pest`; failed tests `Tests\Feature\ExampleTest > beta fails` and `Tests\Feature\ExampleTest > it can add numbers`.
- `failed/one-fail.data-set`: command `vendor/bin/pest`; failed test `Tests\Unit\ExampleTest > it adds with data set "(1, 2)"`.
