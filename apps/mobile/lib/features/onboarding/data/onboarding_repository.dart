import '../../../core/database/app_database.dart';
import '../domain/onboarding_profile.dart';
import '../domain/subject_catalogue.dart';

/// Persistence seam for the learner's setup.
///
/// Production uses SQLite. Tests inject an in-memory implementation so the
/// onboarding behaviour can be exercised without platform channels.
abstract interface class OnboardingRepository {
  Future<OnboardingProfile?> load();

  Future<void> save(OnboardingProfile profile);
}

class SqliteOnboardingRepository implements OnboardingRepository {
  const SqliteOnboardingRepository(this._database);

  final AppDatabase _database;

  @override
  Future<OnboardingProfile?> load() async {
    final row = await _database.readOnboardingProfile();
    if (row == null) return null;

    final exam = Exam.fromId(row['exam_id'] as String?) ?? Exam.jamb;
    final codes = await _database.readOnboardingSubjectCodes();

    return OnboardingProfile(
      name: row['learner_name'] as String? ?? '',
      exam: exam,
      subjectCodes: codes.where(SubjectCatalogue.contains),
      completed: (row['completed'] as int? ?? 0) == 1,
    );
  }

  @override
  Future<void> save(OnboardingProfile profile) {
    return _database.writeOnboardingProfile(
      name: profile.name,
      examId: profile.exam.id,
      subjectCodes: profile.subjectCodes,
      completed: profile.completed,
    );
  }
}
