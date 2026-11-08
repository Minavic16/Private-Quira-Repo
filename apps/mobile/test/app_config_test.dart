import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/core/config/app_config.dart';

void main() {
  group('AppEnvironment', () {
    test('accepts documented aliases', () {
      expect(AppEnvironment.parse('dev'), AppEnvironment.development);
      expect(AppEnvironment.parse(' STAGE '), AppEnvironment.staging);
      expect(AppEnvironment.parse('PROD'), AppEnvironment.production);
    });

    test('rejects unknown environments', () {
      expect(
        () => AppEnvironment.parse('sandbox'),
        throwsA(isA<ArgumentError>()),
      );
    });
  });

  group('AppConfig', () {
    test('reads safe development defaults', () {
      final config = AppConfig.fromEnvironment();

      expect(config.environment, AppEnvironment.development);
      expect(
        config.apiBaseUrl.toString(),
        'http://10.0.2.2:8080/api/v1',
      );
      expect(config.databaseName, AppConfig.defaultDatabaseName);
    });

    test('rejects a relative API URL', () {
      expect(
        () => AppConfig(
          environment: AppEnvironment.development,
          apiBaseUrl: Uri.parse('/api/v1'),
        ),
        throwsA(isA<ArgumentError>()),
      );
    });

    test('rejects a non-HTTP scheme', () {
      expect(
        () => AppConfig(
          environment: AppEnvironment.development,
          apiBaseUrl: Uri.parse('ftp://example.com/api/v1'),
        ),
        throwsA(isA<ArgumentError>()),
      );
    });

    test('requires HTTPS in production', () {
      expect(
        () => AppConfig(
          environment: AppEnvironment.production,
          apiBaseUrl: Uri.parse('http://api.example.com/api/v1'),
        ),
        throwsA(isA<ArgumentError>()),
      );

      final config = AppConfig(
        environment: AppEnvironment.production,
        apiBaseUrl: Uri.parse('https://api.example.com/api/v1'),
      );
      expect(config.environment, AppEnvironment.production);
    });

    test('rejects an empty database name', () {
      expect(
        () => AppConfig(
          environment: AppEnvironment.development,
          apiBaseUrl: Uri.parse('http://127.0.0.1:8080/api/v1'),
          databaseName: '  ',
        ),
        throwsA(isA<ArgumentError>()),
      );
    });
  });
}
