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
                    // Aplicația nu face cereri în rețea: deschide pagina de lansări în browser, numai la apăsare.
                    Link(L.s("update_check"), destination: URL(string: "https://github.com/chiuta/PELICULA/releases")!)
                    Text(L.s("m_update_note")).font(.footnote).foregroundStyle(.secondary)
                }
            }
            .navigationTitle(L.s("tab_settings"))
        }
    }
}
