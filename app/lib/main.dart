import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';
import 'package:rommdeck/src/rust/api/app.dart' as core;
import 'package:rommdeck/src/rust/api/types.dart';
import 'package:rommdeck/src/rust/frb_generated.dart';

// Temporary bootstrap screen proving the Rust bridge works end to end.
// Replaced by the real shell in the UI work item.
Future<void> main() async {
  await RustLib.init();
  final support = await getApplicationSupportDirectory();
  String libraryBase;
  try {
    libraryBase = (await getApplicationDocumentsDirectory()).path;
  } on MissingPlatformDirectoryException {
    libraryBase = support.path; // headless/minimal desktops have no Documents folder
  }
  final status = await core.appStart(
    config: StartConfig(
      dataDir: support.path,
      defaultLibraryDir: '$libraryBase/RommDeck/Library',
      demoMode: true,
    ),
  );
  final platforms = await core.platforms();
  runApp(BootstrapApp(status: status, platforms: platforms));
}

class BootstrapApp extends StatelessWidget {
  const BootstrapApp({super.key, required this.status, required this.platforms});

  final AppStatus status;
  final List<PlatformTile> platforms;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'RommDeck',
      home: Scaffold(
        appBar: AppBar(title: Text('RommDeck — ${status.demoMode ? 'demo' : status.serverUrl}')),
        body: ListView(
          children: [
            for (final p in platforms)
              ListTile(
                leading: CircleAvatar(backgroundColor: Color(p.color)),
                title: Text(p.name),
                subtitle: Text('${p.gameCount} games, ${p.installedCount} installed'),
              ),
          ],
        ),
      ),
    );
  }
}
