import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:quira_mobile/core/theme/quira_theme.dart';
import 'package:quira_mobile/shared/widgets/quira_button.dart';

void configureSurface(
  WidgetTester tester, {
  Size size = const Size(390, 844),
  double textScale = 1,
}) {
  tester.view.physicalSize = size;
  tester.view.devicePixelRatio = 1;
  tester.platformDispatcher.textScaleFactorTestValue = textScale;
  addTearDown(tester.view.resetPhysicalSize);
  addTearDown(tester.view.resetDevicePixelRatio);
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
}

Future<void> pumpQuira(
  WidgetTester tester,
  Widget child, {
  Size size = const Size(390, 844),
  double textScale = 1,
  bool disableAnimations = false,
}) async {
  configureSurface(tester, size: size, textScale: textScale);
  await tester.pumpWidget(
    MaterialApp(
      theme: QuiraTheme.light,
      builder: (context, appChild) {
        final data = MediaQuery.of(context)
            .copyWith(disableAnimations: disableAnimations);
        return MediaQuery(
          data: data,
          child: appChild ?? const SizedBox.shrink(),
        );
      },
      home: child,
    ),
  );
  await tester.pump();
}

Finder buttonWithLabel(String label) {
  return find.byWidgetPredicate(
    (widget) => widget is QuiraButton && widget.label == label,
  );
}

QuiraButton buttonWidget(WidgetTester tester, String label) {
  return tester.widget<QuiraButton>(buttonWithLabel(label));
}
