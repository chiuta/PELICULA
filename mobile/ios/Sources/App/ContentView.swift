import SwiftUI

enum Page: String, CaseIterable, Identifiable {
    case record, library, settings
    var id: String { rawValue }
    var title: String {
        switch self {
        case .record: return L.s("tab_record")
        case .library: return L.s("tab_library")
        case .settings: return L.s("tab_settings")
        }
    }
    var icon: String {
        switch self {
        case .record: return "record.circle"
        case .library: return "film.stack"
        case .settings: return "gearshape"
        }
    }
}

/// iPhone (lățime compactă): bară de file. iPad (lățime regulată): bară laterală + panou de detaliu.
struct ContentView: View {
    @Environment(\.horizontalSizeClass) private var hsc
    @AppStorage("lang") private var lang = ""
    @State private var section: Page? = .record

    var body: some View {
        Group {
            if hsc == .compact {
                TabView {
                    ForEach(Page.allCases) { s in
                        page(s).tabItem { Label(s.title, systemImage: s.icon) }
                    }
                }
            } else {
                NavigationSplitView {
                    List(Page.allCases, selection: $section) { s in
                        Label(s.title, systemImage: s.icon).tag(Optional(s))
                    }
                    .navigationTitle("PELICULA")
                } detail: {
                    page(section ?? .record)
                }
            }
        }
        .id(lang)
        .environment(\.layoutDirection, L.direction)
    }

    @ViewBuilder
    private func page(_ s: Page) -> some View {
        switch s {
        case .record: RecordView()
        case .library: LibraryView()
        case .settings: SettingsView()
        }
    }
}
