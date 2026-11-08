import 'onboarding_rules.dart';
import 'subject_catalogue.dart';

/// A learner's locally stored setup.
///
/// The constructor repairs untrusted persisted data: selections are
/// reconciled against the approved rules and an incomplete draft can never be
/// marked as completed.
class OnboardingProfile {
  factory OnboardingProfile({
    required String name,
    required Exam exam,
    required Iterable<String> subjectCodes,
    bool completed = false,
  }) {
    final reconciled = OnboardingRules.reconcile(exam, subjectCodes);
    final isComplete = OnboardingRules.describe(exam, reconciled).complete;

    return OnboardingProfile._(
      name: OnboardingRules.sanitizeName(name),
      exam: exam,
      subjectCodes: reconciled,
      completed: completed && isComplete,
    );
  }

  const OnboardingProfile._({
    required this.name,
    required this.exam,
    required this.subjectCodes,
    required this.completed,
  });

  factory OnboardingProfile.empty() {
    return OnboardingProfile(name: '', exam: Exam.jamb, subjectCodes: const []);
  }

  final String name;
  final Exam exam;
  final List<String> subjectCodes;
  final bool completed;

  bool get hasName => name.isNotEmpty;

  String get displayName => hasName ? name : 'Learner';

  String get initial {
    final source = hasName ? name : 'Learner';
    return source.substring(0, 1).toUpperCase();
  }

  int get subjectCount => subjectCodes.length;

  List<Subject> get subjects => List<Subject>.unmodifiable(
        subjectCodes.map(SubjectCatalogue.find).whereType<Subject>(),
      );

  bool get isComplete => OnboardingRules.describe(exam, subjectCodes).complete;

  OnboardingSelection get selection =>
      OnboardingRules.describe(exam, subjectCodes);

  OnboardingProfile copyWith({
    String? name,
    Exam? exam,
    Iterable<String>? subjectCodes,
    bool? completed,
  }) {
    return OnboardingProfile(
      name: name ?? this.name,
      exam: exam ?? this.exam,
      subjectCodes: subjectCodes ?? this.subjectCodes,
      completed: completed ?? this.completed,
    );
  }

  @override
  bool operator ==(Object other) {
    if (other is! OnboardingProfile) return false;
    if (other.name != name ||
        other.exam != exam ||
        other.completed != completed ||
        other.subjectCodes.length != subjectCodes.length) {
      return false;
    }
    for (var index = 0; index < subjectCodes.length; index += 1) {
      if (other.subjectCodes[index] != subjectCodes[index]) return false;
    }
    return true;
  }

  @override
  int get hashCode =>
      Object.hash(name, exam, completed, Object.hashAll(subjectCodes));
}
