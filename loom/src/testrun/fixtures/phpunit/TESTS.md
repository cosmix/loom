# PHPUnit fixture scenarios

The documented output represents `tests/ExampleTest.php` with three methods:
`testAlphaPasses`, `testBetaFails`, and `testGammaPasses`.

- `one-pass`: `vendor/bin/phpunit --filter 'testAlphaPasses' tests/ExampleTest.php`
- `one-fail`: `vendor/bin/phpunit --filter 'testBetaFails' tests/ExampleTest.php`
- `no-match`: `vendor/bin/phpunit --filter 'testMissing' tests/ExampleTest.php`
- `suite`: `vendor/bin/phpunit`

## Failure forms (failed/)

- `failed/one-fail.multi`: `vendor/bin/phpunit` — failed tests: `ExampleTest::testBoom`, `ExampleTest::testBetaFails`
- `failed/one-fail.data-set`: `vendor/bin/phpunit` — failed tests: `Tests\Unit\ExampleTest::testAdds with data set #1 (1, 2)`, `Tests\Unit\ExampleTest::testAdds with data set "two" (2, 3)`
