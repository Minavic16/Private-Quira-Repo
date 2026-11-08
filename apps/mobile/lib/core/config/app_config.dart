/// Build-time configuration.
///
/// Values are supplied with `--dart-define` so that no environment-specific
/// URL or secret is compiled into source control. The defaults target the
/// Android emulator's host loopback.
enum AppEnvironment {
  development,
  staging,
  production;

  static AppEnvironment parse(String value) {
    return switch (value.trim().toLowerCase()) {
      'development' || 'dev' => AppEnvironment.development,
      'staging' || 'stage' => AppEnvironment.staging,
      'production' || 'prod' => AppEnvironment.production,
      _ => throw ArgumentError.value(
          value,
          'QUIRA_ENV',
          'expected development, staging or production',
        ),
    };
  }

  String get label => switch (this) {
        AppEnvironment.development => 'Development',
        AppEnvironment.staging => 'Staging',
        AppEnvironment.production => 'Production',
      };
}

class AppConfig {
  AppConfig({
    required this.environment,
    required this.apiBaseUrl,
    this.databaseName = defaultDatabaseName,
  }) {
    final scheme = apiBaseUrl.scheme;
    if (!apiBaseUrl.hasScheme || apiBaseUrl.host.isEmpty) {
      throw ArgumentError.value(
        apiBaseUrl,
        'apiBaseUrl',
        'must be an absolute URL',
      );
    }
    if (scheme != 'http' && scheme != 'https') {
      throw ArgumentError.value(
        apiBaseUrl,
        'apiBaseUrl',
        'must use http or https',
      );
    }
    if (environment == AppEnvironment.production && scheme != 'https') {
      throw ArgumentError.value(
        apiBaseUrl,
        'apiBaseUrl',
        'production requires https',
      );
    }
    if (databaseName.trim().isEmpty) {
      throw ArgumentError.value(
        databaseName,
        'databaseName',
        'must not be empty',
      );
    }
  }

  static const String defaultDatabaseName = 'quira.db';

  final AppEnvironment environment;
  final Uri apiBaseUrl;
  final String databaseName;

  /// Reads values compiled with `--dart-define`.
  ///
  /// Example:
  /// `flutter run --dart-define=QUIRA_API_BASE_URL=https://api.example.com/api/v1`
  static AppConfig fromEnvironment() {
    return AppConfig(
      environment: AppEnvironment.parse(
        const String.fromEnvironment(
          'QUIRA_ENV',
          defaultValue: 'development',
        ),
      ),
      apiBaseUrl: Uri.parse(
        const String.fromEnvironment(
          'QUIRA_API_BASE_URL',
          defaultValue: 'http://10.0.2.2:8080/api/v1',
        ),
      ),
      databaseName: const String.fromEnvironment(
        'QUIRA_DATABASE_NAME',
        defaultValue: defaultDatabaseName,
      ),
    );
  }
}
