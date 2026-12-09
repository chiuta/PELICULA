import SwiftUI
import AVKit

struct LibraryView: View {
    @Environment(\.horizontalSizeClass) private var hsc
    @State private var items: [Recording] = Store.list()
    @State private var query = ""
    @State private var selected: Recording?
    @State private var confirm: Recording?
    @State private var playing: Recording?

    private var shown: [Recording] { query.isEmpty ? items : items.filter { $0.name.localizedCaseInsensitiveContains(query) } }

    var body: some View {
        Group {
            if hsc == .compact { list } else {
                HStack(spacing: 0) {
                    list.frame(maxWidth: 380)
                    Divider()
                    detail.frame(maxWidth: .infinity)
                }
            }
        }
        .onAppear { items = Store.list() }
        .sheet(item: $playing) { r in VideoPlayer(player: AVPlayer(url: r.url)).ignoresSafeArea() }
    }

    private var list: some View {
        VStack {
            TextField(L.s("search"), text: $query).textFieldStyle(.roundedBorder).padding([.horizontal, .top])
            if shown.isEmpty { Text(L.s("empty_library")).foregroundColor(.secondary).padding() }
            List(shown) { r in
                Button { selected = r; if hsc == .compact { playing = r } } label: {
                    HStack {
                        Image(systemName: "film")
                        VStack(alignment: .leading) {
                            Text(r.name).lineLimit(1)
                            Text(ByteCountFormatter.string(fromByteCount: r.size, countStyle: .file)).font(.caption).foregroundColor(.secondary)
                        }
                    }
                }
                .swipeActions {
                    Button(role: .destructive) { Store.delete(r); items = Store.list() } label: { Label(L.s("delete"), systemImage: "trash") }
                }
            }
            .listStyle(.plain)
        }
    }

    private var detail: some View {
        VStack(spacing: 16) {
            if let r = selected {
                Text(r.name).font(.headline)
                if let img = Store.thumbnail(r) { Image(uiImage: img).resizable().scaledToFit().frame(maxHeight: 360).cornerRadius(8) }
                HStack {
                    Button(L.s("open")) { playing = r }.buttonStyle(.borderedProminent)
                    ShareLink(item: r.url) { Label(L.s("share"), systemImage: "square.and.arrow.up") }.buttonStyle(.bordered)
                    Button(L.s("save")) { Store.saveToPhotos(r) }.buttonStyle(.bordered)
                    Button(confirm == r ? L.s("confirm_delete") : L.s("delete"), role: .destructive) {
                        if confirm == r { Store.delete(r); items = Store.list(); selected = nil; confirm = nil } else { confirm = r }
                    }.buttonStyle(.bordered)
                }
            } else { Text(L.s("empty_library")).foregroundColor(.secondary) }
            Spacer()
        }.padding()
    }
}
