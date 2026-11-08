import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/core/design/quira_tokens.dart';
import 'package:quira_mobile/core/theme/quira_theme.dart';
import 'package:quira_mobile/features/home/home_screen.dart';
import 'package:quira_mobile/features/learn/learn_screen.dart';
import 'package:quira_mobile/features/onboarding/domain/onboarding_profile.dart';
import 'package:quira_mobile/features/onboarding/domain/subject_catalogue.dart';
import 'package:quira_mobile/features/onboarding/onboarding_screen.dart';
import 'package:quira_mobile/features/profile/profile_screen.dart';
import 'package:quira_mobile/features/progress/progress_screen.dart';
import 'package:quira_mobile/features/shell/quira_shell.dart';
import 'package:quira_mobile/shared/widgets/quira_backdrop.dart';
import 'package:quira_mobile/shared/widgets/quira_button.dart';

import 'support/fakes.dart';

/// Set QUIRA_SCREENSHOTS=true to write PNGs into `apps/mobile/screenshots/`.
/// The test is skipped by default because pixel output depends on the host
/// engine and should not make CI flaky.
const bool _enabled = bool.fromEnvironment('QUIRA_SCREENSHOTS');

void main() {
  var shotKey = GlobalKey();

  setUpAll(() async {
    if (!_enabled) return;
    final fonts = <String, String>{
      'Onest': 'assets/fonts/Onest-Variable.ttf',
      'YoungSerif': 'assets/fonts/YoungSerif-Regular.ttf',
      'QuiraSymbols': 'assets/fonts/DejaVuSans.ttf',
    };
    for (final entry in fonts.entries) {
      final bytes = await File(entry.value).readAsBytes();
      final loader = FontLoader(entry.key)
        ..addFont(Future<ByteData>.value(ByteData.sublistView(bytes)));
      await loader.load();
    }

    // Widget tests do not bundle the Material icon font. Load the copy from
    // the local Flutter SDK so captured screenshots match a device build.
    final flutterRoot = Platform.environment['FLUTTER_ROOT'];
    if (flutterRoot != null) {
      final iconFile = File(
        '$flutterRoot/bin/cache/artifacts/material_fonts/'
        'MaterialIcons-Regular.otf',
      );
      if (iconFile.existsSync()) {
        final iconBytes = await iconFile.readAsBytes();
        final iconLoader = FontLoader('MaterialIcons')
          ..addFont(Future<ByteData>.value(ByteData.sublistView(iconBytes)));
        await iconLoader.load();
      }
    }
  });

  Future<void> pumpShot(
    WidgetTester tester,
    Widget child, {
    Size size = const Size(390, 844),
    double textScale = 1,
  }) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    tester.platformDispatcher.textScaleFactorTestValue = textScale;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);

    shotKey = GlobalKey();
    await tester.pumpWidget(
      MaterialApp(
        key: UniqueKey(),
        debugShowCheckedModeBanner: false,
        theme: QuiraTheme.light,
        home: RepaintBoundary(
          key: shotKey,
          child: QuiraBackdrop(child: child),
        ),
      ),
    );
    await tester.pumpAndSettle();
  }

  Future<void> capture(WidgetTester tester, String name) async {
    final boundary =
        shotKey.currentContext!.findRenderObject()! as RenderRepaintBoundary;
    final image = await tester.runAsync(
      () => boundary.toImage(pixelRatio: 2),
    );
    final data = await tester.runAsync(
      () => image!.toByteData(format: ui.ImageByteFormat.png),
    );
    image!.dispose();

    final directory = Directory('screenshots')..createSync(recursive: true);
    File('${directory.path}/$name.png')
        .writeAsBytesSync(data!.buffer.asUint8List());
  }

  final profile = OnboardingProfile(
    name: 'Ada Obi',
    exam: Exam.waec,
    subjectCodes: const ['PHY', 'CHEM', 'BIO', 'ECON', 'GOVT', 'LIT', 'COMM'],
    completed: true,
  );

  final jambProfile = OnboardingProfile(
    name: 'Ada Obi',
    exam: Exam.jamb,
    subjectCodes: const ['PHY', 'CHEM', 'BIO'],
  );

  Widget page(Widget child) {
    return Scaffold(
      backgroundColor: QuiraColors.transparent,
      body: child,
    );
  }

  Widget shell() {
    return QuiraShell(profile: profile, onEditSetup: () async {});
  }

  testWidgets(
    'captures every setup state at phone and wide sizes',
    (tester) async {
      await pumpShot(
        tester,
        OnboardingScreen(
          repository: MemoryOnboardingRepository(),
          initialProfile: OnboardingProfile.empty(),
        ),
      );
      await capture(tester, 'after-setup-390');

      await pumpShot(
        tester,
        OnboardingScreen(
          repository: MemoryOnboardingRepository(),
          initialProfile: jambProfile,
        ),
      );
      await tester.drag(
        find.byType(SingleChildScrollView),
        const Offset(0, -320),
      );
      await tester.pumpAndSettle();
      await capture(tester, 'after-setup-subjects-390');
      await capture(tester, '02-onboarding-subjects');
      expect(find.text('4 of 4 selected'), findsOneWidget);

      await pumpShot(
        tester,
        OnboardingScreen(
          repository: MemoryOnboardingRepository(),
          initialProfile: profile,
          mode: OnboardingMode.edit,
        ),
      );
      await capture(tester, 'after-setup-edit-390');
      await capture(tester, '08-onboarding-edit');
      expect(buttonLabel(tester, 'Save changes').onPressed, isNotNull);

      await pumpShot(
        tester,
        OnboardingScreen(
          repository: MemoryOnboardingRepository(),
          initialProfile: OnboardingProfile.empty(),
        ),
        size: const Size(1280, 900),
      );
      await capture(tester, 'after-setup-1280');

      await pumpShot(
        tester,
        OnboardingScreen(
          repository: MemoryOnboardingRepository(),
          initialProfile: jambProfile,
        ),
        size: const Size(1280, 900),
      );
      await tester.drag(
        find.byType(SingleChildScrollView),
        const Offset(0, -260),
      );
      await tester.pumpAndSettle();
      await capture(tester, 'after-setup-subjects-1280');

      await pumpShot(
        tester,
        OnboardingScreen(
          repository: MemoryOnboardingRepository(),
          initialProfile: profile,
          mode: OnboardingMode.edit,
        ),
        size: const Size(1280, 900),
      );
      await capture(tester, 'after-setup-edit-1280');
    },
    skip: !_enabled,
  );

  testWidgets(
    'captures every phone tab',
    (tester) async {
      await pumpShot(tester, shell());
      await capture(tester, 'after-home-390');

      await pumpShot(tester, shell());
      await tester.tap(find.byKey(const ValueKey('nav-learn')));
      await tester.pumpAndSettle();
      await capture(tester, 'after-learn-390');

      await pumpShot(tester, shell());
      await tester.tap(find.byKey(const ValueKey('nav-progress')));
      await tester.pumpAndSettle();
      await capture(tester, 'after-progress-390');

      await pumpShot(tester, shell());
      await tester.tap(find.byKey(const ValueKey('nav-profile')));
      await tester.pumpAndSettle();
      await capture(tester, 'after-profile-390');
    },
    skip: !_enabled,
  );

  testWidgets(
    'captures every wide tab',
    (tester) async {
      await pumpShot(tester, shell(), size: const Size(1280, 900));
      await capture(tester, 'after-home-1280');

      await pumpShot(tester, shell(), size: const Size(1280, 900));
      await tester.tap(find.byKey(const ValueKey('nav-learn')));
      await tester.pumpAndSettle();
      await capture(tester, 'after-learn-1280');

      await pumpShot(tester, shell(), size: const Size(1280, 900));
      await tester.tap(find.byKey(const ValueKey('nav-progress')));
      await tester.pumpAndSettle();
      await capture(tester, 'after-progress-1280');

      await pumpShot(tester, shell(), size: const Size(1280, 900));
      await tester.tap(find.byKey(const ValueKey('nav-profile')));
      await tester.pumpAndSettle();
      await capture(tester, 'after-profile-1280');
    },
    skip: !_enabled,
  );

  testWidgets(
    'captures page-only views',
    (tester) async {
      await pumpShot(
        tester,
        page(HomeScreen(profile: profile, onNavigate: (_) {})),
      );
      await capture(tester, '03-home');

      await pumpShot(tester, page(LearnScreen(profile: profile)));
      await capture(tester, '04-learn');

      await pumpShot(tester, page(ProgressScreen(profile: profile)));
      await capture(tester, '05-progress');

      await pumpShot(
        tester,
        page(ProfileScreen(profile: profile, onEditSetup: () async {})),
      );
      await capture(tester, '06-profile');
    },
    skip: !_enabled,
  );
}

QuiraButton buttonLabel(WidgetTester tester, String label) {
  return tester.widget<QuiraButton>(
    find.byWidgetPredicate(
      (widget) => widget is QuiraButton && widget.label == label,
    ),
  );
}
