import 'package:flutter/foundation.dart';

import '../../core/auth/auth_repository.dart';
import '../../core/auth/auth_session.dart';
import '../../core/network/api_client.dart';
import '../onboarding/domain/onboarding_profile.dart';
import 'data/curriculum_repository.dart';
import 'data/learning_repository.dart';
import 'domain/learning_models.dart';

class LessonLaunch {
  const LessonLaunch({required this.session, required this.next});

  final LessonSession session;
  final NextStep next;
}

/// Coordinates authentication, delivery and the Learning Engine for the
/// learner UI. Offline behaviour is explicit: a cached lesson may be read, and
/// an answer is queued, but no feedback, diagnosis or mastery is invented.
class LearningController extends ChangeNotifier {
  LearningController({
    required LearningRepository repository,
    required AuthRepository auth,
    required CurriculumRepository curriculum,
    required OnboardingProfile profile,
  }) : _repository = repository,
       _auth = auth,
       _curriculum = curriculum,
       _profile = profile;

  final LearningRepository _repository;
  final AuthRepository _auth;
  final CurriculumRepository _curriculum;
  final OnboardingProfile _profile;

  AuthSession? _session;
  List<DeliveredPackage> _packages = const [];
  bool _loading = false;
  bool _offline = false;
  String? _error;
  int _syncCount = 0;

  AuthSession? get session => _session;
  List<DeliveredPackage> get packages => _packages;
  bool get loading => _loading;
  bool get offline => _offline;
  String? get error => _error;
  bool get isGuest => _session?.guest ?? true;
  int get syncCount => _syncCount;

  /// Restores or creates the guest session, drains any queued responses and
  /// loads released lessons for the learner's saved subjects.
  Future<void> initialize() async {
    if (_loading) return;
    _loading = true;
    _error = null;
    notifyListeners();
    try {
      _session = await _auth.restore(
        displayName: _profile.name.isEmpty ? null : _profile.name,
      );
      try {
        await _repository.syncPendingResponses();
        _syncCount += 1;
      } on ApiException {
        // Delivery can still work; queued work stays durable.
      }
      await _loadDelivery();
      _offline = false;
    } catch (error) {
      _offline = _isOffline(error);
      _error = friendlyError(error);
    } finally {
      _loading = false;
      notifyListeners();
    }
  }

  Future<void> refresh() => initialize();

  Future<void> _loadDelivery() async {
    final subjectIds = await _curriculum.subjectIdsByCode();
    final selected = <String>[];
    for (final code in _profile.subjectCodes) {
      final id = subjectIds[code.toUpperCase()];
      if (id != null) selected.add(id);
    }

    final scopes = <DeliveryScope>[];
    if (selected.isEmpty) {
      scopes.add(_scope());
    } else {
      for (final subjectId in selected) {
        scopes.add(_scope(subjectId: subjectId));
      }
    }

    final packages = <String, DeliveredPackage>{};
    var sawNetworkFailure = false;
    for (final scope in scopes) {
      try {
        final manifest = await _repository.delivery(scope);
        if (manifest == null) continue;
        for (final package in manifest.lessons) {
          packages['${package.packageId}@${package.packageVersion}'] = package;
        }
      } on ApiException catch (error) {
        if (error.isRetryable || error.statusCode == 0) {
          sawNetworkFailure = true;
          continue;
        }
        rethrow;
      }
    }
    _packages = List.unmodifiable(packages.values);
    _offline = sawNetworkFailure;
    if (_offline && _packages.isNotEmpty) {
      _error =
          'Showing downloaded lessons. New answers will queue until the '
          'server is reachable.';
    }
  }

  DeliveryScope _scope({String? subjectId}) => DeliveryScope(
    channel: 'stable',
    subjectId: subjectId,
    locale: 'en-NG',
    schemaVersion: contentDeliverySchemaVersion,
    platform: 'android',
  );

  Future<LessonLaunch> startLesson(DeliveredPackage package) async {
    if (!package.isLesson) {
      throw const FormatException('package has no lesson');
    }
    _session ??= await _auth.restore(
      createGuestIfMissing: true,
      displayName: _profile.name.isEmpty ? null : _profile.name,
    );
    final session = await _repository.startLesson(
      packageId: package.packageId,
      packageVersion: package.packageVersion,
      lessonId: package.lessonIds.first,
    );
    // Baseline is optional in the approved contract. Skipping it is explicit
    // and must never be presented as evidence about the learner.
    await _repository.submitBaseline(
      sessionId: session.sessionId,
      questionVersionIds: const [],
      skipped: true,
    );
    final next = await _repository.nextStep(session.sessionId);
    return LessonLaunch(session: session, next: next);
  }

  Future<NextStep> nextStep(String sessionId) =>
      _repository.nextStep(sessionId);

  Future<NextStep?> cachedNextStep(String sessionId) =>
      _repository.cachedNextStep(sessionId);

  Future<Submission> submitResponse({
    required String sessionId,
    required StepView step,
    required String responseText,
    int? confidence,
  }) {
    return _repository.submitResponse(
      sessionId: sessionId,
      step: step,
      responseText: responseText,
      selfReportedConfidence: confidence,
    );
  }

  Future<NextStep> completeStep({
    required String sessionId,
    required String stepId,
  }) {
    return _repository.completeStep(sessionId: sessionId, stepId: stepId);
  }

  Future<LessonSession> pause(String sessionId) => _repository.pause(sessionId);

  Future<LessonSession> resume(String sessionId) =>
      _repository.resume(sessionId);

  Future<LessonSession> complete(String sessionId) =>
      _repository.complete(sessionId);

  Future<ProgressSummary> progress() => _repository.progress();

  Future<void> syncPendingResponses() async {
    try {
      await _repository.syncPendingResponses();
      _syncCount += 1;
      _error = null;
    } catch (error) {
      _error = friendlyError(error);
    }
    notifyListeners();
  }

  static bool _isOffline(Object error) {
    return error is ApiException &&
        (error.statusCode == 0 || error.isRetryable);
  }

  static String friendlyError(Object error) {
    if (error is ApiException) {
      return switch (error.code) {
        'network_unavailable' || 'timeout' =>
          'The server could not be reached. Check your connection and try '
              'again. Downloaded lessons are still readable.',
        'unauthenticated' =>
          'Your session has expired. Reconnect to continue. Queued answers '
              'stay on this device and are never reassigned.',
        'too_many_requests' =>
          'Too many attempts. Try again in '
              '${error.retryAfterSeconds ?? 60} seconds.',
        'service_unavailable' =>
          'Quira is temporarily unavailable. Your saved work has not been '
              'discarded.',
        _ => 'Quira could not complete that request. ${error.message}',
      };
    }
    if (error is ResponseQueuedOffline) {
      return 'Your answer is saved on this device and will be sent when the '
          'server is reachable.';
    }
    return 'Quira could not open this lesson. Nothing has been lost.';
  }
}
