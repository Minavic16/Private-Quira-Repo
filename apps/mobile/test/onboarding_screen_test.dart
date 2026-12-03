import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/features/onboarding/domain/onboarding_profile.dart';
import 'package:quira_mobile/features/onboarding/domain/subject_catalogue.dart';
import 'package:quira_mobile/features/onboarding/onboarding_screen.dart';
import 'package:quira_mobile/shared/widgets/quira_button.dart';
import 'package:quira_mobile/shared/widgets/subject_tile.dart';

import 'support/fakes.dart';
import 'support/pump.dart';

void main() {
  Future<void> tapSubject(
    WidgetTester tester,
    String code, {
    bool settle = true,
  }) async {
    final finder = find.byKey(ValueKey('subject-$code'));
    await tester.ensureVisible(finder);
    await tester.pumpAndSettle();
    await tester.tap(finder);
    if (settle) {
      await tester.pumpAndSettle();
    } else {
      await tester.pump(const Duration(milliseconds: 400));
    }
  }

  Future<void> pumpOnboarding(
    WidgetTester tester, {
    OnboardingProfile? initialProfile,
    MemoryOnboardingRepository? repository,
    ValueChanged<OnboardingProfile>? onCompleted,
    OnboardingMode mode = OnboardingMode.firstRun,
    Size size = const Size(390, 844),
    double textScale = 1,
    bool disableAnimations = false,
  }) {
    return pumpQuira(
      tester,
      OnboardingScreen(
        repository: repository ?? MemoryOnboardingRepository(),
        initialProfile: initialProfile ?? OnboardingProfile.empty(),
        mode: mode,
        onCompleted: onCompleted,
      ),
      size: size,
      textScale: textScale,
      disableAnimations: disableAnimations,
    );
  }

  testWidgets('shows the JAMB baseline with Continue disabled', (tester) async {
    await pumpOnboarding(tester);

    expect(find.text("Let's get started"), findsOneWidget);
    expect(find.text('1 of 4 selected'), findsOneWidget);
    expect(find.text('Choose 3 more'), findsWidgets);
    expect(buttonWidget(tester, 'Continue').onPressed, isNull);

    final english = tester.widget<SubjectTile>(
      find.byKey(const ValueKey('subject-ENG')),
    );
    expect(english.selected, isTrue);
    expect(english.required, isTrue);

    final physics = tester.widget<SubjectTile>(
      find.byKey(const ValueKey('subject-PHY')),
    );
    expect(physics.selected, isFalse);
    expect(physics.required, isFalse);
  });

  testWidgets('three JAMB optionals enable Continue and save completion', (
    tester,
  ) async {
    final repository = MemoryOnboardingRepository();
    OnboardingProfile? completed;

    await pumpOnboarding(
      tester,
      repository: repository,
      onCompleted: (profile) => completed = profile,
    );

    await tapSubject(tester, 'PHY');
    await tapSubject(tester, 'CHEM');

    expect(find.text('3 of 4 selected'), findsOneWidget);
    expect(buttonWidget(tester, 'Continue').onPressed, isNull);

    await tapSubject(tester, 'BIO');

    expect(find.text('4 of 4 selected'), findsOneWidget);
    expect(find.text('All selected'), findsOneWidget);
    expect(find.text('Ready to continue'), findsNothing);
    expect(buttonWidget(tester, 'Continue').onPressed, isNotNull);

    await tester.tap(buttonWithLabel('Continue'));
    await tester.pumpAndSettle();

    expect(completed, isNotNull);
    expect(completed!.completed, isTrue);
    expect(completed!.subjectCodes, ['ENG', 'PHY', 'CHEM', 'BIO']);
    expect(repository.stored, completed);
  });

  testWidgets('compulsory English refuses deselection with feedback', (
    tester,
  ) async {
    await pumpOnboarding(tester);

    await tapSubject(tester, 'ENG', settle: false);

    expect(
      find.text('English Language is required for JAMB UTME.'),
      findsOneWidget,
    );
    expect(find.text('1 of 4 selected'), findsOneWidget);
  });

  testWidgets('a fifth JAMB subject is refused at the limit', (tester) async {
    await pumpOnboarding(tester);

    await tapSubject(tester, 'PHY');
    await tapSubject(tester, 'CHEM');
    await tapSubject(tester, 'BIO');
    await tapSubject(tester, 'ECON', settle: false);

    expect(find.textContaining('already have 4 subjects'), findsOneWidget);
    expect(find.text('4 of 4 selected'), findsOneWidget);
  });

  testWidgets('switching to WAEC adds Mathematics and preserves optionals', (
    tester,
  ) async {
    await pumpOnboarding(tester);

    await tapSubject(tester, 'PHY');
    await tester.ensureVisible(find.byKey(const ValueKey('exam-waec')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('exam-waec')));
    await tester.pumpAndSettle();

    expect(find.text('3 of 9 selected'), findsOneWidget);
    expect(buttonWidget(tester, 'Continue').onPressed, isNull);

    final mathematics = tester.widget<SubjectTile>(
      find.byKey(const ValueKey('subject-MATH')),
    );
    expect(mathematics.selected, isTrue);
    expect(mathematics.required, isTrue);

    final physics = tester.widget<SubjectTile>(
      find.byKey(const ValueKey('subject-PHY')),
    );
    expect(physics.selected, isTrue);
  });

  testWidgets('restores a saved WAEC draft and optional name', (tester) async {
    final profile = OnboardingProfile(
      name: 'Ada Obi',
      exam: Exam.waec,
      subjectCodes: const ['PHY', 'CHEM'],
    );

    await pumpOnboarding(tester, initialProfile: profile);

    expect(find.text('4 of 9 selected'), findsOneWidget);
    expect(find.text('Choose 5 more'), findsWidgets);

    final field = tester.widget<TextField>(find.byType(TextField));
    expect(field.controller!.text, 'Ada Obi');

    final mathematics = tester.widget<SubjectTile>(
      find.byKey(const ValueKey('subject-MATH')),
    );
    expect(mathematics.selected, isTrue);
    expect(mathematics.required, isTrue);
  });

  testWidgets('edit mode pre-fills the profile and saves through a route', (
    tester,
  ) async {
    final profile = OnboardingProfile(
      name: 'Ada',
      exam: Exam.jamb,
      subjectCodes: const ['PHY', 'CHEM', 'BIO'],
      completed: true,
    );
    final repository = MemoryOnboardingRepository(stored: profile);

    await pumpQuira(
      tester,
      _EditLauncher(repository: repository),
      size: const Size(390, 844),
    );
    await tester.tap(find.text('Open edit setup'));
    await tester.pumpAndSettle();

    expect(find.text('Edit your setup'), findsOneWidget);
    expect(find.text('4 of 4 selected'), findsOneWidget);

    await tester.tap(buttonWithLabel('Save changes'));
    await tester.pumpAndSettle();

    expect(find.text('Open edit setup'), findsOneWidget);
    expect(repository.saveCount, 1);
    expect(repository.stored!.completed, isTrue);
  });

  testWidgets('renders without overflow at realistic Android sizes', (
    tester,
  ) async {
    const sizes = [
      Size(320, 568),
      Size(360, 740),
      Size(390, 844),
      Size(412, 915),
      Size(800, 1280),
    ];

    for (final size in sizes) {
      await pumpOnboarding(tester, size: size);
      await tester.pumpAndSettle();
      expect(
        tester.takeException(),
        isNull,
        reason: 'overflow at ${size.width}x${size.height}',
      );
    }

    await pumpOnboarding(tester, size: const Size(360, 740), textScale: 1.3);
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull, reason: 'overflow at 1.3x text');
  });

  testWidgets('reduced motion still updates selection state', (tester) async {
    await pumpOnboarding(tester, disableAnimations: true);

    await tapSubject(tester, 'PHY');

    expect(find.text('2 of 4 selected'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('the action bar does not cover the scrollable body', (
    tester,
  ) async {
    await pumpOnboarding(tester);
    await tester.pumpAndSettle();

    final viewport = tester.getSize(find.byType(SingleChildScrollView));
    expect(viewport.height, greaterThan(500));
    expect(find.text("Let's get started"), findsOneWidget);
    expect(tester.getTopLeft(find.text('Subjects')).dy, lessThan(844));
  });
}

class _EditLauncher extends StatelessWidget {
  const _EditLauncher({required this.repository});

  final MemoryOnboardingRepository repository;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Center(
        child: Builder(
          builder: (context) {
            return QuiraButton(
              label: 'Open edit setup',
              onPressed: () {
                final profile = OnboardingProfile(
                  name: 'Ada',
                  exam: Exam.jamb,
                  subjectCodes: const ['PHY', 'CHEM', 'BIO'],
                  completed: true,
                );
                Navigator.of(context).push<OnboardingProfile>(
                  MaterialPageRoute(
                    builder: (_) => OnboardingScreen(
                      repository: repository,
                      initialProfile: profile,
                      mode: OnboardingMode.edit,
                    ),
                  ),
                );
              },
            );
          },
        ),
      ),
    );
  }
}
