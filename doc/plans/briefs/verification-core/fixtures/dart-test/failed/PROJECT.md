# Project the `failed/` scenarios were captured from

Dart 3.5.1 package, `dart pub get --offline` (test 1.26.3). Each scenario is `<command>` run in the project root; the `command:` line of its `.meta` says which.

## pubspec.yaml

```yaml
name: fixture_dart
description: fixture project for failed-test parsing
publish_to: none
environment:
  sdk: ^3.5.0
dev_dependencies:
  test: ^1.25.0
```

## lib/calc.dart

```dart
int add(int a, int b) => a + b;
```

## test/fixture_test.dart

```dart
import 'package:fixture_dart/calc.dart';
import 'package:test/test.dart';

void main() {
  test('alpha_passes', () {
    expect(add(2, 2), equals(4));
  });
  test('beta_fails', () {
    expect(add(2, 2), equals(5), reason: 'deliberate failure');
  });
  test('gamma_passes', () {
    expect(add(1, 1), equals(2));
  });
}
```

## test/forms_test.dart

```dart
import 'dart:async';

import 'package:fixture_dart/calc.dart';
import 'package:test/test.dart';

void main() {
  group('outer', () {
    group('inner', () {
      test('deep fails', () {
        expect(add(1, 1), equals(3));
      });
      test('deep passes', () {
        expect(add(1, 1), equals(2));
      });
    });
    test('sibling passes', () {
      expect(add(1, 2), equals(3));
    });
  });
  test('name with spaces (parens) [brackets] + * ? and a \' quote', () {
    expect(add(2, 3), equals(6));
  });
  test('throws outside an assertion', () {
    throw StateError('boom');
  });
  test('async error', () async {
    await Future<void>.error(ArgumentError('late'));
  });
  test('times out', () async {
    await Future<void>.delayed(const Duration(seconds: 5));
  }, timeout: const Timeout(Duration(milliseconds: 300)));
  test('plain pass', () {});
}
```

## test/pattern_test.dart

```dart
import 'package:test/test.dart';

void main() {
  test('pipe a|b fails', () => expect(1, equals(2)));
  test('pipe a', () {});
  test('curly {x} {1,2} fails', () => expect(1, equals(2)));
  test(r'dollar $HOME and ^caret fails', () => expect(1, equals(2)));
  test(r'backslash \d and "quotes" fails', () => expect(1, equals(2)));
  test('unicode naïve ✓ fails', () => expect(1, equals(2)));
  test('beta', () {});
  test('beta_fails', () => expect(1, equals(2)));
  test('beta_fails_extra', () {});
}
```

## test/setup_test.dart

```dart
import 'package:test/test.dart';

void main() {
  group('needs setup', () {
    setUpAll(() {
      throw StateError('setup broke');
    });
    test('first', () {});
    test('second', () {});
  });
  test('after the group', () {});
}
```

## test/broken_test.dart

```dart
import 'package:test/test.dart';

void main() {
  test('never loads', () {
    expect(1, equals(1))  this is a deliberate syntax error
  });
}
```

