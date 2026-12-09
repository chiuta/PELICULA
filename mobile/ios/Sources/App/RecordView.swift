import SwiftUI
import ReplayKit

/// Selectorul de difuzare al sistemului (ReplayKit) legat de extensia PELICULA.
struct BroadcastPicker: UIViewRepresentable {
    func makeUIView(context: Context) -> RPSystemBroadcastPickerView {
        let v = RPSystemBroadcastPickerView(frame: CGRect(x: 0, y: 0, width: 64, height: 64))
        v.preferredExtension = "tf.trom.pelicula.BroadcastExtension"
        v.showsMicrophoneButton = true
        return v
    }
    func updateUIView(_ uiView: RPSystemBroadcastPickerView, context: Context) {}
}

struct RecordView: View {
    var body: some View {
        ScrollView {
            VStack(spacing: 20) {
                Text(L.s("ready")).font(.largeTitle.bold())
                Text(L.s("m_ios_broadcast")).font(.headline).multilineTextAlignment(.center)
                BroadcastPicker().frame(width: 96, height: 96)
                    .background(Circle().fill(Color.red.opacity(0.85)))
                    .overlay(Image(systemName: "record.circle").font(.system(size: 44)).foregroundColor(.white).allowsHitTesting(false))
                Text(L.s("m_rec_hint")).font(.callout).multilineTextAlignment(.center).foregroundColor(.secondary)
            }
            .frame(maxWidth: 560)
            .padding(24)
            .frame(maxWidth: .infinity)
        }
    }
}
