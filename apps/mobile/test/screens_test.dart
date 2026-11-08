import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/features/learn/learn_screen.dart';
import 'package:quira_mobile/features/onboarding/domain/onboarding_profile.dart';
import 'package:quira_mobile/features/onboarding/domain/subject_catalogue.dart';
import 'package:quira_mobile/features/profile/profile_screen.dart';
import 'package:quira_mobile/features/progress/progress_screen.dart';

import 'support/pump.dart';

void main() {
  final profile = OnboardingProfile(
    name: 'Ada Obi',
    exam: Exam.jamb,
    subjectCodes: const ['PHY', 'CHEM', 'BIO'],
    completed: true,
  );

  Widget page(Widget child) => Scaffold(body: child);

  testWidgets('Learn filters the learner’s own subjects', (tester) async {
    await pumpQuira(tester, page(LearnScreen(profile: profile)));

    expect(find.byKey(const ValueKey('learn-PHY')), findsOneWidget);
    expect(find.byKey(const ValueKey('learn-CHEM')), findsOneWidget);
    expect(find.byKey(const ValueKey('learn-MATH')), findsNothing);

    final search = find.descendant(
      of: find.byKey(const ValueKey('learn-search')),
      matching: find.byType(TextField),
    );
    await tester.enterText(search, 'phys');
    await tester.pump();

    expect(find.byKey(const ValueKey('learn-PHY')), findsOneWidget);
    expect(find.byKey(const ValueKey('learn-CHEM')), findsNothing);

    await tester.enterText(search, 'zzzz');
    await tester.pump();

    expect(find.text('No matching subjects'), findsOneWidget);

    await tester.tap(find.text('Clear search'));
    await tester.pump();

    expect(find.byKey(const ValueKey('learn-CHEM')), findsOneWidget);
  });

  testWidgets('Learn subject preview is explicit about missing lessons',
      (tester) async {
    await pumpQuira(tester, page(LearnScreen(profile: profile)));

    await tester.tap(find.byKey(const ValueKey('learn-PHY')));
    await tester.pumpAndSettle();

    expect(find.text('Physics'), findsWidgets);
    expect(
      find.textContaining('Your subject choice is saved'),
      findsOneWidget,
    );

    await tester.tap(find.text('Close'));
    await tester.pumpAndSettle();

    expect(find.textContaining('Your subject choice is saved'), findsNothing);
  });

  testWidgets('Progress starts honestly at zero mastery', (tester) async {
    await pumpQuira(tester, page(ProgressScreen(profile: profile)));

    expect(find.text('0%'), findsOneWidget);
    expect(find.text('No mastery recorded'), findsOneWidget);
    expect(find.text('Understanding'), findsOneWidget);
    expect(find.text('Application'), findsOneWidget);
    expect(find.text('Retention'), findsOneWidget);
    expect(find.text('Not started'), findsNWidgets(3));
    expect(find.text('0 of 4 subjects practised'), findsOneWidget);
  });

  testWidgets('Profile shows the saved setup and opens editing',
      (tester) async {
    var edited = 0;

    await pumpQuira(
      tester,
      page(
        ProfileScreen(
          profile: profile,
          onEditSetup: () async => edited += 1,
        ),
      ),
    );

    expect(find.text('Ada Obi'), findsOneWidget);
    expect(find.text('JAMB UTME'), findsWidgets);
    expect(find.text('4 selected'), findsOneWidget);
    expect(find.text('Physics'), findsOneWidget);
    expect(find.text('Chemistry'), findsOneWidget);
    expect(find.text('Biology'), findsOneWidget);
    expect(find.text('English Language'), findsOneWidget);

    await tester.ensureVisible(find.text('Edit setup'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Edit setup'));
    await tester.pump();

    expect(edited, 1);
  });

  testWidgets('screens render at a compact width without overflow',
      (tester) async {
    for (final screen in <Widget>[
      LearnScreen(profile: profile),
      ProgressScreen(profile: profile),
      ProfileScreen(profile: profile, onEditSetup: () async {}),
    ]) {
      await pumpQuira(tester, page(screen), size: const Size(320, 568));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
    }
  });
}
