import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/features/onboarding/domain/onboarding_profile.dart';
import 'package:quira_mobile/features/onboarding/domain/subject_catalogue.dart';
import 'package:quira_mobile/features/shell/quira_nav.dart';
import 'package:quira_mobile/features/shell/quira_shell.dart';

import 'support/pump.dart';

void main() {
  final profile = OnboardingProfile(
    name: 'Ada Obi',
    exam: Exam.waec,
    subjectCodes: const ['PHY', 'CHEM', 'BIO', 'ECON', 'GOVT', 'LIT', 'COMM'],
    completed: true,
  );

  Future<void> pumpShell(
    WidgetTester tester, {
    Future<void> Function()? onEditSetup,
    Size size = const Size(390, 844),
  }) {
    return pumpQuira(
      tester,
      QuiraShell(profile: profile, onEditSetup: onEditSetup ?? () async {}),
      size: size,
    );
  }

  int? selectedIndex(WidgetTester tester) {
    return tester.widget<IndexedStack>(find.byType(IndexedStack)).index;
  }

  Finder nav(String destination) {
    return find.byKey(ValueKey('nav-$destination'));
  }

  testWidgets('opens on Home with four destinations', (tester) async {
    await pumpShell(tester);

    expect(find.text('Ada Obi'), findsWidgets);
    expect(find.text('Start your first lesson'), findsOneWidget);
    expect(selectedIndex(tester), 0);

    for (final destination in ['home', 'learn', 'progress', 'profile']) {
      expect(nav(destination), findsOneWidget);
    }
    expect(find.byType(QuiraBottomNav), findsOneWidget);
    expect(find.byType(QuiraNavRail), findsNothing);
  });

  testWidgets('each destination selects its page and keeps the stack intact', (
    tester,
  ) async {
    await pumpShell(tester);

    await tester.tap(nav('learn'));
    await tester.pumpAndSettle();
    expect(selectedIndex(tester), 1);
    expect(find.text('Learn'), findsWidgets);

    await tester.tap(nav('progress'));
    await tester.pumpAndSettle();
    expect(selectedIndex(tester), 2);
    expect(find.text('Progress'), findsWidgets);

    await tester.tap(nav('profile'));
    await tester.pumpAndSettle();
    expect(selectedIndex(tester), 3);
    expect(find.text('Profile'), findsWidgets);

    await tester.tap(nav('home'));
    await tester.pumpAndSettle();
    expect(selectedIndex(tester), 0);
  });

  testWidgets('switching destinations preserves Learn search state', (
    tester,
  ) async {
    await pumpShell(tester);

    await tester.tap(nav('learn'));
    await tester.pumpAndSettle();

    final search = find.descendant(
      of: find.byKey(const ValueKey('learn-search')),
      matching: find.byType(TextField),
    );
    await tester.enterText(search, 'phys');
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('learn-PHY')), findsOneWidget);
    expect(find.byKey(const ValueKey('learn-CHEM')), findsNothing);

    await tester.tap(nav('home'));
    await tester.pumpAndSettle();
    expect(selectedIndex(tester), 0);

    await tester.tap(nav('learn'));
    await tester.pumpAndSettle();
    expect(selectedIndex(tester), 1);

    final field = tester.widget<TextField>(search);
    expect(field.controller!.text, 'phys');
    expect(find.byKey(const ValueKey('learn-PHY')), findsOneWidget);
    expect(find.byKey(const ValueKey('learn-CHEM')), findsNothing);
  });

  testWidgets('Android back returns to Home before leaving the shell', (
    tester,
  ) async {
    await pumpShell(tester);

    await tester.tap(nav('progress'));
    await tester.pumpAndSettle();
    expect(selectedIndex(tester), 2);

    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();

    expect(selectedIndex(tester), 0);
  });

  testWidgets('wide layout replaces the bottom bar with a rail', (
    tester,
  ) async {
    await pumpShell(tester, size: const Size(1000, 900));

    expect(find.byType(QuiraNavRail), findsOneWidget);
    expect(find.byType(QuiraBottomNav), findsNothing);

    await tester.tap(nav('progress'));
    await tester.pumpAndSettle();

    expect(selectedIndex(tester), 2);
    expect(find.text('Progress'), findsWidgets);
  });

  testWidgets('profile edit setup action reaches the shell callback', (
    tester,
  ) async {
    var edits = 0;
    await pumpShell(tester, onEditSetup: () async => edits += 1);

    await tester.tap(nav('profile'));
    await tester.pumpAndSettle();

    await tester.ensureVisible(find.text('Edit setup'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Edit setup'));
    await tester.pump();

    expect(edits, 1);
  });

  testWidgets(
    'shell renders compact and text-scaled surfaces without overflow',
    (tester) async {
      for (final size in const [
        Size(320, 568),
        Size(360, 740),
        Size(412, 915),
      ]) {
        await pumpShell(tester, size: size);
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull, reason: 'overflow at $size');

        for (final destination in ['learn', 'progress', 'profile']) {
          await tester.tap(nav(destination));
          await tester.pumpAndSettle();
          expect(
            tester.takeException(),
            isNull,
            reason: 'overflow at $size on $destination',
          );
        }
      }

      await pumpShell(tester, size: const Size(360, 740));
      tester.platformDispatcher.textScaleFactorTestValue = 1.3;
      addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull, reason: 'overflow at 1.3x text');
    },
  );
}
