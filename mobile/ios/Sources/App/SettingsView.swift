import SwiftUI

struct SettingsView: View {
    @AppStorage("lang") private var lang = ""

    var body: some View {
        NavigationStack {
            Form {
                Section(L.s("language")) {
                    Picker(L.s("language"), selection: $lang) {
                        Text(L.s("default_dev")).tag("")
                        ForEach(L.languages, id: \.0) { c, n in Text(n).tag(c) }
                    }
                }
                Section(L.s("tab_about")) {
                    Text(L.s("about_text"))
                    Text(L.s("m_version") + ": " + (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "?"))
                }
            }
            .navigationTitle(L.s("tab_settings"))
        }
    }
}
