# Project the `failed/` scenarios were captured from

Flutter 3.24.1 package (Dart 3.5.1), `flutter pub get --offline`. The test files are those of the dart-test project with `package:flutter_test/flutter_test.dart` in place of `package:test/test.dart`, plus `widget_test.dart`.

## pubspec.yaml

```yaml
name: fixture_flutter
description: fixture project for failed-test parsing
publish_to: none
environment:
  sdk: ^3.5.0
dependencies:
  flutter:
    sdk: flutter
dev_dependencies:
  flutter_test:
    sdk: flutter
```

## lib/calc.dart

```dart
int add(int a, int b) => a + b;
```

## test/fixture_test.dart

```dart
import 'package:fixture_flutter/calc.dart';
import 'package:flutter_test/flutter_test.dart';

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

import 'package:fixture_flutter/calc.dart';
import 'package:flutter_test/flutter_test.dart';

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
import 'package:flutter_test/flutter_test.dart';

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

## test/widget_test.dart

```dart
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('label widget', () {
    testWidgets('shows the label', (WidgetTester tester) async {
      await tester.pumpWidget(const Directionality(
          textDirection: TextDirection.ltr, child: Text('x')));
      expect(find.text('x'), findsOneWidget);
    });
    testWidgets('shows a missing label', (WidgetTester tester) async {
      await tester.pumpWidget(const Directionality(
          textDirection: TextDirection.ltr, child: Text('x')));
      expect(find.text('y'), findsOneWidget);
    });
  });
}
```

## test/setup_test.dart

```dart
import 'package:flutter_test/flutter_test.dart';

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
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('never loads', () {
    expect(1, equals(1))  this is a deliberate syntax error
  });
}
```

