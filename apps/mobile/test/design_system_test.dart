import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/core/design/quira_tokens.dart';
import 'package:quira_mobile/features/onboarding/domain/subject_catalogue.dart';
import 'package:quira_mobile/shared/widgets/exam_card.dart';
import 'package:quira_mobile/shared/widgets/quira_button.dart';
import 'package:quira_mobile/shared/widgets/quira_progress.dart';
import 'package:quira_mobile/shared/widgets/quira_text_field.dart';
import 'package:quira_mobile/shared/widgets/subject_tile.dart';

import 'support/pump.dart';

void main() {
  Future<void> pumpCentered(WidgetTester tester, Widget child) {
    return pumpQuira(
      tester,
      Scaffold(
        body: SafeArea(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(QuiraSpacing.lg),
            child: Center(child: child),
          ),
        ),
      ),
    );
  }

  group('QuiraButton', () {
    testWidgets('meets the regular and compact target heights', (tester) async {
      await pumpCentered(
        tester,
        Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            QuiraButton(label: 'Primary', onPressed: () {}),
            const SizedBox(height: QuiraSpacing.sm),
            QuiraButton(
              label: 'Compact',
              size: QuiraButtonSize.compact,
              onPressed: () {},
            ),
          ],
        ),
      );

      expect(tester.getSize(buttonWithLabel('Primary')).height, 52);
      expect(tester.getSize(buttonWithLabel('Compact')).height, 48);
    });

    testWidgets('shows a visible ring for keyboard focus', (tester) async {
      await pumpCentered(
        tester,
        QuiraButton(label: 'Primary', onPressed: () {}),
      );

      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pumpAndSettle();

      expect(
        find.byKey(const ValueKey('quira-focus-ring')),
        findsOneWidget,
      );
    });

    testWidgets('disabled and loading buttons do not fire', (tester) async {
      var taps = 0;
      await pumpCentered(
        tester,
        Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            QuiraButton(label: 'Disabled', onPressed: null),
            const SizedBox(height: QuiraSpacing.sm),
            QuiraButton(
              label: 'Loading',
              loading: true,
              onPressed: () => taps += 1,
            ),
            const SizedBox(height: QuiraSpacing.sm),
            QuiraButton(
              label: 'Enabled',
              onPressed: () => taps += 1,
            ),
          ],
        ),
      );

      await tester.tap(buttonWithLabel('Disabled'), warnIfMissed: false);
      await tester.tap(buttonWithLabel('Loading'), warnIfMissed: false);
      await tester.pump();
      expect(taps, 0);

      await tester.tap(buttonWithLabel('Enabled'));
      await tester.pump();
      expect(taps, 1);
    });

    testWidgets('exposes a semantic label for loading state', (tester) async {
      await pumpCentered(
        tester,
        QuiraButton(
          label: 'Continue',
          loading: true,
          onPressed: () {},
        ),
      );

      expect(find.bySemanticsLabel('Continue, loading'), findsOneWidget);
    });
  });

  group('QuiraTextField', () {
    testWidgets('wires the label, optional badge, hint and error',
        (tester) async {
      await pumpCentered(
        tester,
        const QuiraTextField(
          label: 'Your name',
          optional: true,
          hintText: 'How should Quira address you?',
          errorText: 'Please check this value',
        ),
      );

      expect(find.text('Your name'), findsOneWidget);
      expect(find.text('Optional'), findsOneWidget);
      expect(find.text('How should Quira address you?'), findsOneWidget);
      expect(find.text('Please check this value'), findsOneWidget);
      expect(find.byType(TextField), findsOneWidget);
    });

    testWidgets('reports changes and caps typed length', (tester) async {
      String? changed;
      await pumpCentered(
        tester,
        QuiraTextField(
          label: 'Your name',
          maxLength: 5,
          onChanged: (value) => changed = value,
        ),
      );

      await tester.enterText(find.byType(TextField), 'Ada Obi');
      await tester.pump();

      expect(changed, 'Ada O');
    });
  });

  group('SubjectTile', () {
    testWidgets('marks required and selected subjects accessibly',
        (tester) async {
      var taps = 0;
      await pumpCentered(
        tester,
        SubjectTile(
          subject: SubjectCatalogue.find('ENG')!,
          selected: true,
          required: true,
          onTap: () => taps += 1,
        ),
      );

      expect(find.text('English Language'), findsOneWidget);
      expect(find.text('Required'), findsOneWidget);
      expect(find.bySemanticsLabel('English Language, required subject'),
          findsOneWidget);

      await tester.tap(find.byType(SubjectTile));
      expect(taps, 1);
    });

    testWidgets('shows add and remove affordances for optional subjects',
        (tester) async {
      await pumpCentered(
        tester,
        Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            SubjectTile(
              subject: SubjectCatalogue.find('PHY')!,
              selected: false,
              required: false,
              onTap: () {},
            ),
            const SizedBox(height: QuiraSpacing.sm),
            SubjectTile(
              subject: SubjectCatalogue.find('CHEM')!,
              selected: true,
              required: false,
              onTap: () {},
            ),
          ],
        ),
      );

      expect(find.byIcon(Icons.add_rounded), findsOneWidget);
      expect(find.byIcon(Icons.check_rounded), findsOneWidget);
      expect(find.text('Required'), findsNothing);
      expect(tester.getSize(find.byType(SubjectTile).first).height,
          greaterThanOrEqualTo(64));
    });
  });

  testWidgets('ExamCard communicates selection', (tester) async {
    await pumpCentered(
      tester,
      Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          ExamCard(exam: Exam.jamb, selected: true, onTap: () {}),
          const SizedBox(height: QuiraSpacing.sm),
          ExamCard(exam: Exam.waec, selected: false, onTap: () {}),
        ],
      ),
    );

    expect(find.text('JAMB UTME'), findsOneWidget);
    expect(find.text('WAEC SSCE'), findsOneWidget);
    expect(find.byIcon(Icons.check_rounded), findsOneWidget);
    expect(find.byType(InkWell), findsNWidgets(2));
  });

  group('progress indicators', () {
    testWidgets('clamps values above one and below zero', (tester) async {
      await pumpCentered(
        tester,
        Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const QuiraProgressBar(key: ValueKey('over'), value: 2),
            const SizedBox(height: QuiraSpacing.sm),
            const QuiraProgressBar(key: ValueKey('under'), value: -1),
          ],
        ),
      );
      await tester.pumpAndSettle();

      final over = tester.widget<FractionallySizedBox>(
        find.descendant(
          of: find.byKey(const ValueKey('over')),
          matching: find.byType(FractionallySizedBox),
        ),
      );
      final under = tester.widget<FractionallySizedBox>(
        find.descendant(
          of: find.byKey(const ValueKey('under')),
          matching: find.byType(FractionallySizedBox),
        ),
      );

      expect(over.widthFactor, 1);
      expect(under.widthFactor, 0);
    });

    testWidgets('segmented ring exposes a mastery percentage', (tester) async {
      final semantics = tester.ensureSemantics();

      await pumpCentered(
        tester,
        const QuiraSegmentedRing(
          value: 0.5,
          child: Text('50%'),
        ),
      );

      expect(find.bySemanticsLabel(RegExp('50 percent')), findsOneWidget);
      expect(find.text('50%'), findsOneWidget);
      semantics.dispose();
    });
  });

  test('tokens keep the approved brand direction', () {
    expect(QuiraColors.brown, const Color(0xFF54453A));
    expect(QuiraColors.canvas, const Color(0xFFF5F2EC));
    expect(QuiraColors.accent, const Color(0xFFF5A524));
    expect(QuiraType.family, 'Onest');
    expect(QuiraType.displayFamily, 'YoungSerif');
    expect(QuiraSpacing.md, 16);
  });
}
