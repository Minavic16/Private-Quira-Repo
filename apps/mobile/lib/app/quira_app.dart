import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../core/auth/auth_repository.dart';
import '../core/auth/auth_store.dart';
import '../core/config/app_config.dart';
import '../core/database/app_database.dart';
import '../core/design/quira_tokens.dart';
import '../core/network/api_client.dart';
import '../core/theme/quira_theme.dart';
import '../features/learning/data/curriculum_repository.dart';
import '../features/learning/data/learning_repository.dart';
import '../features/learning/learning_controller.dart';
import '../features/onboarding/data/onboarding_repository.dart';
import '../features/onboarding/domain/onboarding_profile.dart';
import '../features/onboarding/onboarding_screen.dart';
import '../features/shell/quira_shell.dart';
import '../shared/widgets/quira_backdrop.dart';
import '../shared/widgets/quira_brand.dart';
import '../shared/widgets/quira_button.dart';

class QuiraApp extends StatelessWidget {
  const QuiraApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Quira',
      debugShowCheckedModeBanner: false,
      theme: QuiraTheme.light,
      builder: (context, child) {
        return QuiraBackdrop(child: child ?? const SizedBox.shrink());
      },
      home: const QuiraRoot(),
    );
  }
}

/// Boots local persistence, then shows setup until a completed profile exists.
/// A failure is presented honestly with a retry instead of silently continuing
/// with a partially initialised app.
class QuiraRoot extends StatefulWidget {
  const QuiraRoot({super.key});

  @override
  State<QuiraRoot> createState() => _QuiraRootState();
}

class _QuiraRootState extends State<QuiraRoot> {
  AppDatabase? _database;
  AppConfig? _config;
  OnboardingRepository? _repository;
  OnboardingProfile? _profile;
  LearningController? _learning;
  ApiClient? _api;
  Object? _bootError;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    unawaited(_bootstrap());
  }

  Future<void> _bootstrap() async {
    _disposeLearning();
    final previous = _database;
    if (previous != null) {
      await previous.close();
      _database = null;
    }

    AppDatabase? database;
    try {
      final config = AppConfig.fromEnvironment();
      database = await AppDatabase.open(databaseName: config.databaseName);
      final repository = SqliteOnboardingRepository(database);
      final profile = await repository.load();
      final resolved = profile ?? OnboardingProfile.empty();

      if (!mounted) {
        await database.close();
        return;
      }

      final learning = resolved.completed
          ? _createLearning(config, database, resolved)
          : null;
      setState(() {
        _config = config;
        _database = database;
        _repository = repository;
        _profile = resolved;
        _learning = learning;
        _bootError = null;
        _loading = false;
      });
      if (learning != null) unawaited(learning.initialize());
    } catch (error) {
      _disposeLearning();
      await database?.close();
      if (!mounted) return;

      setState(() {
        _bootError = error;
        _loading = false;
      });
    }
  }

  LearningController _createLearning(
    AppConfig config,
    AppDatabase database,
    OnboardingProfile profile,
  ) {
    final store = SecureAuthSessionStore();
    final api = ApiClient(
      baseUrl: config.apiBaseUrl,
      transport: IoApiTransport(),
      tokenProvider: () async => (await store.read())?.token,
    );
    _api = api;
    final auth = AuthRepository(client: api, store: store);
    return LearningController(
      repository: HttpLearningRepository(
        client: api,
        database: database,
        auth: auth,
      ),
      auth: auth,
      curriculum: CurriculumRepository(api),
      profile: profile,
    );
  }

  void _disposeLearning() {
    _learning?.dispose();
    _learning = null;
    _api?.close();
    _api = null;
  }

  void _startLearning(OnboardingProfile profile) {
    final config = _config;
    final database = _database;
    if (config == null || database == null || !profile.completed) {
      _disposeLearning();
      return;
    }
    _disposeLearning();
    final learning = _createLearning(config, database, profile);
    setState(() => _learning = learning);
    unawaited(learning.initialize());
  }

  void _retry() {
    setState(() {
      _loading = true;
      _bootError = null;
    });
    unawaited(_bootstrap());
  }

  void _completeSetup(OnboardingProfile profile) {
    setState(() => _profile = profile);
    _startLearning(profile);
  }

  Future<void> _editSetup() async {
    final repository = _repository;
    final profile = _profile;
    if (repository == null || profile == null) return;

    final updated = await Navigator.of(context).push<OnboardingProfile>(
      MaterialPageRoute(
        fullscreenDialog: true,
        builder: (context) => OnboardingScreen(
          repository: repository,
          initialProfile: profile,
          mode: OnboardingMode.edit,
        ),
      ),
    );

    if (!mounted || updated == null) return;
    setState(() => _profile = updated);
    _startLearning(updated);
  }

  @override
  void dispose() {
    _disposeLearning();
    final database = _database;
    if (database != null) {
      unawaited(database.close());
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (_loading) {
      return const _BootSplash();
    }
    if (_bootError != null) {
      return _BootFailure(error: _bootError!, onRetry: _retry);
    }

    final profile = _profile;
    if (profile == null) {
      return const _BootSplash();
    }

    final child = profile.completed
        ? QuiraShell(
            key: const ValueKey('shell'),
            profile: profile,
            onEditSetup: _editSetup,
            learning: _learning,
          )
        : OnboardingScreen(
            key: const ValueKey('onboarding'),
            repository: _repository!,
            initialProfile: profile,
            onCompleted: _completeSetup,
          );

    return AnimatedSwitcher(
      duration: QuiraMotion.scaled(context, QuiraMotion.emphasized),
      switchInCurve: QuiraMotion.enter,
      switchOutCurve: QuiraMotion.exit,
      transitionBuilder: (child, animation) {
        return FadeTransition(
          opacity: animation,
          child: SlideTransition(
            position: Tween<Offset>(
              begin: const Offset(0, 0.02),
              end: Offset.zero,
            ).animate(animation),
            child: child,
          ),
        );
      },
      child: child,
    );
  }
}

class _BootSplash extends StatelessWidget {
  const _BootSplash();

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: QuiraColors.transparent,
      body: SafeArea(
        child: Center(
          child: Semantics(
            label: 'Opening Quira',
            liveRegion: true,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                const QuiraWordmark(size: 34),
                const SizedBox(height: QuiraSpacing.lg),
                const SizedBox(
                  width: 22,
                  height: 22,
                  child: CircularProgressIndicator(strokeWidth: 2),
                ),
                const SizedBox(height: QuiraSpacing.md),
                Text('Opening your study space', style: QuiraType.bodySmall),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _BootFailure extends StatelessWidget {
  const _BootFailure({required this.error, required this.onRetry});

  final Object error;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: QuiraColors.transparent,
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(QuiraSpacing.xl),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 480),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const QuiraWordmark(size: 30),
                  const SizedBox(height: QuiraSpacing.xxl),
                  Text(
                    'Quira could not open its local data.',
                    style: QuiraType.headlineMedium,
                  ),
                  const SizedBox(height: QuiraSpacing.sm),
                  Text(
                    'Your device may be out of storage, or the app may not '
                    'have permission to write its database. Nothing has been '
                    'lost. Try again, and if the problem continues, reinstall '
                    'the app.',
                    style: QuiraType.bodyMedium,
                  ),
                  if (kDebugMode) ...[
                    const SizedBox(height: QuiraSpacing.md),
                    Container(
                      width: double.infinity,
                      padding: const EdgeInsets.all(QuiraSpacing.sm),
                      decoration: BoxDecoration(
                        color: QuiraColors.dangerSoft,
                        borderRadius: BorderRadius.circular(QuiraRadius.sm),
                      ),
                      child: SelectableText(
                        error.toString(),
                        style: QuiraType.bodySmall.copyWith(
                          color: QuiraColors.danger,
                        ),
                      ),
                    ),
                  ],
                  const SizedBox(height: QuiraSpacing.xl),
                  QuiraButton(
                    label: 'Try again',
                    icon: Icons.refresh_rounded,
                    onPressed: onRetry,
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
