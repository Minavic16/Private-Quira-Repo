/// Learner-facing Learning Engine and Content Engine contracts.
///
/// These models contain only what the authenticated learner API returns. They
/// never include answer keys, acceptable-answer lists or mastery claims.
library;

class DeliveryScope {
  const DeliveryScope({
    required this.channel,
    required this.locale,
    required this.schemaVersion,
    this.subjectId,
    this.topicId,
    this.objectiveId,
    this.platform,
  });

  final String channel;
  final String locale;
  final String schemaVersion;
  final String? subjectId;
  final String? topicId;
  final String? objectiveId;
  final String? platform;

  String get key => [
    'channel=$channel',
    'subject=${subjectId ?? '-'}',
    'topic=${topicId ?? '-'}',
    'objective=${objectiveId ?? '-'}',
    'locale=$locale',
    'schema=$schemaVersion',
    'platform=${platform ?? '-'}',
  ].join(';');

  Map<String, String?> toQuery() => {
    'channel': channel,
    'subject_id': subjectId,
    'topic_id': topicId,
    'objective_id': objectiveId,
    'locale': locale,
    'schema_version': schemaVersion,
    'platform': platform,
  };

  factory DeliveryScope.fromJson(Map<String, dynamic> json) {
    return DeliveryScope(
      channel: json['channel'] as String? ?? '',
      locale: json['locale'] as String? ?? '',
      schemaVersion: json['schema_version'] as String? ?? '',
      subjectId: json['subject_id'] as String?,
      topicId: json['topic_id'] as String?,
      objectiveId: json['objective_id'] as String?,
      platform: json['platform'] as String?,
    );
  }
}

class DeliveredPackage {
  const DeliveredPackage({
    required this.packageId,
    required this.packageVersion,
    required this.contentHash,
    required this.packageKind,
    required this.title,
    required this.lessonIds,
    required this.questionVersionIds,
    required this.assetIds,
  });

  final String packageId;
  final String packageVersion;
  final String contentHash;
  final String packageKind;
  final String title;
  final List<String> lessonIds;
  final List<String> questionVersionIds;
  final List<String> assetIds;

  bool get isLesson => packageKind == 'lesson' && lessonIds.isNotEmpty;

  String get packageKey => '$packageId@$packageVersion';

  factory DeliveredPackage.fromJson(Map<String, dynamic> json) {
    return DeliveredPackage(
      packageId: _required(json, 'package_id'),
      packageVersion: _required(json, 'package_version'),
      contentHash: _required(json, 'content_hash'),
      packageKind: _required(json, 'package_kind'),
      title: _required(json, 'title'),
      lessonIds: _strings(json['lesson_ids']),
      questionVersionIds: _strings(json['question_version_ids']),
      assetIds: _strings(json['asset_ids']),
    );
  }
}

class DeliveryManifest {
  const DeliveryManifest({
    required this.manifestVersion,
    required this.releaseId,
    required this.channel,
    required this.scope,
    required this.generatedAt,
    required this.packages,
    required this.assetIds,
    required this.dependencyClosure,
    required this.contentHash,
  });

  final String manifestVersion;
  final String releaseId;
  final String channel;
  final DeliveryScope scope;
  final String generatedAt;
  final List<DeliveredPackage> packages;
  final List<String> assetIds;
  final List<String> dependencyClosure;
  final String contentHash;

  List<DeliveredPackage> get lessons =>
      packages.where((package) => package.isLesson).toList(growable: false);

  factory DeliveryManifest.fromJson(Map<String, dynamic> json) {
    final packages = <DeliveredPackage>[];
    final rawPackages = json['packages'];
    if (rawPackages is List) {
      for (final raw in rawPackages) {
        if (raw is Map<String, dynamic>) {
          packages.add(DeliveredPackage.fromJson(raw));
        }
      }
    }
    final assets = <String>[];
    final rawAssets = json['assets'];
    if (rawAssets is List) {
      for (final raw in rawAssets) {
        if (raw is Map<String, dynamic>) {
          final id = raw['asset_id'];
          if (id is String) assets.add(id);
        }
      }
    }
    final scope = json['scope'];
    return DeliveryManifest(
      manifestVersion: _required(json, 'manifest_version'),
      releaseId: _required(json, 'release_id'),
      channel: _required(json, 'channel'),
      scope: scope is Map<String, dynamic>
          ? DeliveryScope.fromJson(scope)
          : const DeliveryScope(channel: '', locale: '', schemaVersion: ''),
      generatedAt: _required(json, 'generated_at'),
      packages: List.unmodifiable(packages),
      assetIds: List.unmodifiable(assets),
      dependencyClosure: _strings(json['dependency_closure']),
      contentHash: _required(json, 'content_hash'),
    );
  }
}

class LessonSession {
  const LessonSession({
    required this.sessionId,
    required this.learnerId,
    required this.packageId,
    required this.packageVersion,
    required this.packageContentHash,
    required this.lessonId,
    required this.lessonVersion,
    required this.kind,
    required this.runtimeStatus,
    required this.baselineStatus,
    this.currentStepId,
    this.startedAt,
    this.pausedAt,
    this.completedAt,
  });

  final String sessionId;
  final String learnerId;
  final String packageId;
  final String packageVersion;
  final String packageContentHash;
  final String lessonId;
  final String lessonVersion;
  final String kind;
  final String runtimeStatus;
  final String baselineStatus;
  final String? currentStepId;
  final String? startedAt;
  final String? pausedAt;
  final String? completedAt;

  bool get isActive => runtimeStatus == 'in_progress';
  bool get isPaused => runtimeStatus == 'paused';
  bool get isCompleted => runtimeStatus == 'completed';

  factory LessonSession.fromJson(Map<String, dynamic> json) {
    return LessonSession(
      sessionId: _required(json, 'session_id'),
      learnerId: _required(json, 'learner_id'),
      packageId: _required(json, 'package_id'),
      packageVersion: _required(json, 'package_version'),
      packageContentHash: _required(json, 'package_content_hash'),
      lessonId: _required(json, 'lesson_id'),
      lessonVersion: _required(json, 'lesson_version'),
      kind: _required(json, 'kind'),
      runtimeStatus: _required(json, 'runtime_status'),
      baselineStatus: _required(json, 'baseline_status'),
      currentStepId: json['current_step_id'] as String?,
      startedAt: json['started_at'] as String?,
      pausedAt: json['paused_at'] as String?,
      completedAt: json['completed_at'] as String?,
    );
  }
}

class QuestionView {
  const QuestionView({
    required this.questionType,
    required this.stem,
    required this.cognitiveDemand,
    this.questionVersionId,
  });

  final String questionType;
  final String stem;
  final String cognitiveDemand;
  final String? questionVersionId;

  factory QuestionView.fromJson(Map<String, dynamic> json) {
    return QuestionView(
      questionType: _required(json, 'question_type'),
      stem: _required(json, 'stem'),
      cognitiveDemand: _required(json, 'cognitive_demand'),
      questionVersionId: json['question_version_id'] as String?,
    );
  }
}

class StepView {
  const StepView({
    required this.stepId,
    required this.stepIndex,
    required this.stepType,
    required this.purpose,
    required this.objectiveIds,
    required this.required,
    required this.status,
    required this.attemptCount,
    required this.hintLevel,
    required this.feedbackPolicy,
    required this.assetIds,
    this.altText,
    this.transcript,
    this.question,
  });

  final String stepId;
  final int stepIndex;
  final String stepType;
  final String purpose;
  final List<String> objectiveIds;
  final bool required;
  final String status;
  final int attemptCount;
  final int hintLevel;
  final String feedbackPolicy;
  final List<String> assetIds;
  final String? altText;
  final String? transcript;
  final QuestionView? question;

  bool get isQuestion => question != null;

  factory StepView.fromJson(Map<String, dynamic> json) {
    final rawQuestion = json['question'];
    return StepView(
      stepId: _required(json, 'step_id'),
      stepIndex: (json['step_index'] as num?)?.toInt() ?? 0,
      stepType: _required(json, 'step_type'),
      purpose: _required(json, 'purpose'),
      objectiveIds: _strings(json['objective_ids']),
      required: json['required'] as bool? ?? true,
      status: _required(json, 'status'),
      attemptCount: (json['attempt_count'] as num?)?.toInt() ?? 0,
      hintLevel: (json['hint_level'] as num?)?.toInt() ?? 0,
      feedbackPolicy: json['feedback_policy'] as String? ?? '',
      assetIds: _strings(json['asset_ids']),
      altText: json['alt_text'] as String?,
      transcript: json['transcript'] as String?,
      question: rawQuestion is Map<String, dynamic>
          ? QuestionView.fromJson(rawQuestion)
          : null,
    );
  }
}

class NextStep {
  const NextStep({
    required this.session,
    required this.reason,
    required this.nextAction,
    this.step,
  });

  final LessonSession session;
  final StepView? step;
  final String reason;
  final String nextAction;

  factory NextStep.fromJson(Map<String, dynamic> json) {
    final rawStep = json['step'];
    final rawSession = json['session'];
    if (rawSession is! Map<String, dynamic>) {
      throw const FormatException('next step has no session');
    }
    return NextStep(
      session: LessonSession.fromJson(rawSession),
      step: rawStep is Map<String, dynamic> ? StepView.fromJson(rawStep) : null,
      reason: json['reason'] as String? ?? '',
      nextAction: json['next_action'] as String? ?? '',
    );
  }
}

class Feedback {
  const Feedback({
    required this.answerClass,
    required this.message,
    required this.source,
  });

  final String answerClass;
  final String message;
  final String source;

  bool get isCorrect => answerClass == 'correct';
  bool get isIncorrect => answerClass == 'incorrect';
  bool get isInsufficient => answerClass == 'insufficient_evidence';

  factory Feedback.fromJson(Map<String, dynamic> json) {
    return Feedback(
      answerClass: _required(json, 'answer_class'),
      message: _required(json, 'message'),
      source: _required(json, 'source'),
    );
  }
}

class StepState {
  const StepState({
    required this.stepId,
    required this.status,
    required this.attemptCount,
    required this.hintLevel,
  });

  final String stepId;
  final String status;
  final int attemptCount;
  final int hintLevel;

  factory StepState.fromJson(Map<String, dynamic> json) {
    return StepState(
      stepId: _required(json, 'step_id'),
      status: _required(json, 'status'),
      attemptCount: (json['attempt_count'] as num?)?.toInt() ?? 0,
      hintLevel: (json['hint_level'] as num?)?.toInt() ?? 0,
    );
  }
}

class Submission {
  const Submission({
    required this.responseId,
    required this.evidenceId,
    required this.feedback,
    required this.step,
    required this.sessionStatus,
    this.nextStepId,
  });

  final String responseId;
  final String evidenceId;
  final Feedback feedback;
  final StepState step;
  final String? nextStepId;
  final String sessionStatus;

  factory Submission.fromJson(Map<String, dynamic> json) {
    final feedback = json['feedback'];
    final step = json['step'];
    if (feedback is! Map<String, dynamic> || step is! Map<String, dynamic>) {
      throw const FormatException('submission is missing feedback or step');
    }
    return Submission(
      responseId: _required(json, 'response_id'),
      evidenceId: _required(json, 'evidence_id'),
      feedback: Feedback.fromJson(feedback),
      step: StepState.fromJson(step),
      nextStepId: json['next_step_id'] as String?,
      sessionStatus: _required(json, 'session_status'),
    );
  }
}

class BaselineResult {
  const BaselineResult({
    required this.result,
    required this.baselineStatus,
    required this.objectiveIds,
    required this.questionVersionIds,
    required this.rationale,
  });

  final String result;
  final String baselineStatus;
  final List<String> objectiveIds;
  final List<String> questionVersionIds;
  final String rationale;

  factory BaselineResult.fromJson(Map<String, dynamic> json) {
    return BaselineResult(
      result: _required(json, 'result'),
      baselineStatus: _required(json, 'baseline_status'),
      objectiveIds: _strings(json['objective_ids']),
      questionVersionIds: _strings(json['question_version_ids']),
      rationale: _required(json, 'rationale'),
    );
  }
}

class ObjectiveProgress {
  const ObjectiveProgress({
    required this.objectiveId,
    required this.supportingEvidence,
    required this.contradictingEvidence,
    required this.inconclusiveEvidence,
    required this.distinctSessions,
    this.masteryStatus,
  });

  final String objectiveId;
  final int supportingEvidence;
  final int contradictingEvidence;
  final int inconclusiveEvidence;
  final int distinctSessions;
  final String? masteryStatus;

  factory ObjectiveProgress.fromJson(Map<String, dynamic> json) {
    return ObjectiveProgress(
      objectiveId: _required(json, 'objective_id'),
      supportingEvidence: (json['supporting_evidence'] as num?)?.toInt() ?? 0,
      contradictingEvidence:
          (json['contradicting_evidence'] as num?)?.toInt() ?? 0,
      inconclusiveEvidence:
          (json['inconclusive_evidence'] as num?)?.toInt() ?? 0,
      distinctSessions: (json['distinct_sessions'] as num?)?.toInt() ?? 0,
      masteryStatus: json['mastery_status'] as String?,
    );
  }
}

class ProgressSummary {
  const ProgressSummary({required this.objectives, required this.note});

  final List<ObjectiveProgress> objectives;
  final String note;

  factory ProgressSummary.fromJson(Map<String, dynamic> json) {
    final objectives = <ObjectiveProgress>[];
    final raw = json['objectives'];
    if (raw is List) {
      for (final item in raw) {
        if (item is Map<String, dynamic>) {
          objectives.add(ObjectiveProgress.fromJson(item));
        }
      }
    }
    return ProgressSummary(
      objectives: List.unmodifiable(objectives),
      note: _required(json, 'note'),
    );
  }
}

String _required(Map<String, dynamic> json, String key) {
  final value = json[key];
  if (value is! String || value.isEmpty) {
    throw FormatException('response field $key is missing');
  }
  return value;
}

List<String> _strings(Object? value) {
  if (value is! List) return const [];
  return List<String>.unmodifiable(value.whereType<String>());
}
