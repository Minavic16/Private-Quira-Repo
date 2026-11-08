import 'package:quira_mobile/features/onboarding/data/onboarding_repository.dart';
import 'package:quira_mobile/features/onboarding/domain/onboarding_profile.dart';

class MemoryOnboardingRepository implements OnboardingRepository {
  MemoryOnboardingRepository({this.stored});

  OnboardingProfile? stored;
  bool failSave = false;
  int saveCount = 0;

  @override
  Future<OnboardingProfile?> load() async => stored;

  @override
  Future<void> save(OnboardingProfile profile) async {
    saveCount += 1;
    if (failSave) throw StateError('local storage unavailable');
    stored = profile;
  }
}

class FailingLoadRepository implements OnboardingRepository {
  @override
  Future<OnboardingProfile?> load() async {
    throw StateError('load failed');
  }

  @override
  Future<void> save(OnboardingProfile profile) async {}
}
