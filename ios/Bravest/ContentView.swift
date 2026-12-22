import SwiftUI

struct ContentView: View {
    @StateObject private var store = WebViewStore()
    @State private var omnibox = ""
    @FocusState private var omniboxFocused: Bool

    var body: some View {
        VStack(spacing: 0) {
            topBar
            progressBar
            ZStack {
                Color.black
                WebView(store: store)
                    .opacity(store.hasLoadedPage ? 1 : 0)
                    .allowsHitTesting(store.hasLoadedPage)
                if !store.hasLoadedPage {
                    HomeView(
                        onSearch: { query in openSearch(query) },
                        onOpen: { urlString in openURL(urlString) }
                    )
                }
            }
            .background(Color.black)
        }
        .background(Color.black.ignoresSafeArea())
        .preferredColorScheme(.dark)
        .onChange(of: store.currentURL) { _, newValue in
            if !omniboxFocused {
                omnibox = displayURL(newValue)
            }
        }
    }

    private var topBar: some View {
        HStack(spacing: 2) {
            navButton(systemName: "chevron.left", label: "Back", enabled: store.canGoBack) {
                store.goBack()
            }
            navButton(systemName: "chevron.right", label: "Forward", enabled: store.canGoForward) {
                store.goForward()
            }
            navButton(
                systemName: store.isLoading ? "xmark" : "arrow.clockwise",
                label: store.isLoading ? "Stop" : "Reload",
                enabled: store.hasLoadedPage
            ) {
                store.reloadOrStop()
            }

            TextField("Search or type URL", text: $omnibox)
                .focused($omniboxFocused)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled(true)
                .keyboardType(.webSearch)
                .submitLabel(.go)
                .onSubmit { submitOmnibox() }
                .foregroundStyle(.white)
                .tint(.white)
                .padding(.horizontal, 12)
                .frame(minWidth: 0, minHeight: 40)
                .background(Color.braveSurface)
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))

            shareButton
        }
        .padding(.horizontal, 6)
        .frame(minHeight: 52)
        .background(Color.black)
    }

    private var progressBar: some View {
        ProgressView(value: min(max(store.estimatedProgress, 0), 1), total: 1)
            .progressViewStyle(.linear)
            .tint(Color.braveAccent)
            .frame(height: 2)
            .opacity(store.isLoading ? 1 : 0)
    }

    private func navButton(
        systemName: String,
        label: String,
        enabled: Bool,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            Image(systemName: systemName)
                .font(.system(size: 17, weight: .semibold))
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .foregroundStyle(enabled ? Color.white : Color.white.opacity(0.28))
        .disabled(!enabled)
        .accessibilityLabel(label)
    }

    @ViewBuilder
    private var shareButton: some View {
        if let url = URL(string: store.currentURL), !store.currentURL.isEmpty {
            ShareLink(item: url) {
                Image(systemName: "square.and.arrow.up")
                    .font(.system(size: 17, weight: .semibold))
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .foregroundStyle(.white)
            .accessibilityLabel("Share")
        } else {
            Image(systemName: "square.and.arrow.up")
                .font(.system(size: 17, weight: .semibold))
                .foregroundStyle(Color.white.opacity(0.28))
                .frame(width: 44, height: 44)
                .accessibilityHidden(true)
        }
    }

    private func submitOmnibox() {
        let raw = omnibox.trimmingCharacters(in: .whitespacesAndNewlines)
        omniboxFocused = false
        guard !raw.isEmpty, let url = resolveInput(raw) else { return }
        store.load(url)
    }

    private func openSearch(_ query: String) {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, let url = searchURL(for: trimmed) else { return }
        omniboxFocused = false
        store.load(url)
    }

    private func openURL(_ raw: String) {
        guard let url = URL(string: raw) else { return }
        omniboxFocused = false
        store.load(url)
    }

    private func resolveInput(_ raw: String) -> URL? {
        let input = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !input.isEmpty else { return nil }
        let hasScheme = input.range(
            of: #"^[A-Za-z][A-Za-z0-9+.-]*://"#,
            options: .regularExpression
        ) != nil
        let hasSpecialScheme = input.range(
            of: #"^(about|data|file|mailto|tel):"#,
            options: [.regularExpression, .caseInsensitive]
        ) != nil
        if hasScheme || hasSpecialScheme {
            return URL(string: input)
        }
        if input.contains(".") && !input.contains(where: { $0.isWhitespace }) {
            return URL(string: "https://\(input)")
        }
        return searchURL(for: input)
    }

    private func searchURL(for query: String) -> URL? {
        var components = URLComponents(string: "https://search.brave.com/search")
        components?.queryItems = [URLQueryItem(name: "q", value: query)]
        return components?.url
    }

    private func displayURL(_ raw: String) -> String {
        raw == "about:blank" ? "" : raw
    }
}

private struct HomeTile: Identifiable {
    let id = UUID()
    let name: String
    let host: String
    let url: String
    let symbol: String
}

private struct HomeView: View {
    let onSearch: (String) -> Void
    let onOpen: (String) -> Void

    @State private var query = ""
    @FocusState private var searchFocused: Bool

    private let tiles: [HomeTile] = [
        HomeTile(name: "Brave", host: "brave.com", url: "https://brave.com/", symbol: "shield.lefthalf.filled"),
        HomeTile(name: "Search", host: "search.brave.com", url: "https://search.brave.com/", symbol: "magnifyingglass"),
        HomeTile(name: "GitHub", host: "github.com", url: "https://github.com/", symbol: "chevron.left.forwardslash.chevron.right"),
        HomeTile(name: "YouTube", host: "youtube.com", url: "https://youtube.com/", symbol: "play.rectangle.fill"),
        HomeTile(name: "Reddit", host: "reddit.com", url: "https://reddit.com/", symbol: "bubble.left.and.bubble.right.fill"),
        HomeTile(name: "Wikipedia", host: "wikipedia.org", url: "https://wikipedia.org/", symbol: "book.closed.fill"),
    ]

    var body: some View {
        ScrollView {
            VStack(spacing: 18) {
                mark
                VStack(spacing: 4) {
                    Text("Bravest")
                        .font(.system(size: 34, weight: .heavy, design: .rounded))
                        .foregroundStyle(.white)
                    Text("Private search. Fast tabs. Pure black.")
                        .font(.subheadline)
                        .foregroundStyle(Color.white.opacity(0.55))
                }
                searchField
                LazyVGrid(
                    columns: [
                        GridItem(.flexible(), spacing: 12),
                        GridItem(.flexible(), spacing: 12),
                    ],
                    spacing: 12
                ) {
                    ForEach(tiles) { tile in
                        tileButton(tile)
                    }
                }
                .padding(.top, 4)
            }
            .padding(.horizontal, 20)
            .padding(.top, 28)
            .padding(.bottom, 24)
            .frame(maxWidth: 620)
            .frame(maxWidth: .infinity)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(Color.black)
    }

    private var mark: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 22, style: .continuous)
                .fill(Color.black)
                .frame(width: 76, height: 76)
                .overlay(
                    RoundedRectangle(cornerRadius: 22, style: .continuous)
                        .stroke(Color.braveAccent, lineWidth: 2)
                )
            HStack(spacing: 0) {
                Text("B")
                    .foregroundStyle(.white)
                Text(".")
                    .foregroundStyle(Color.braveAccent)
            }
            .font(.system(size: 44, weight: .black, design: .rounded))
        }
        .accessibilityHidden(true)
    }

    private var searchField: some View {
        HStack(spacing: 8) {
            TextField("Search with Brave", text: $query)
                .focused($searchFocused)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled(true)
                .keyboardType(.webSearch)
                .submitLabel(.search)
                .onSubmit { submitSearch() }
                .foregroundStyle(.white)
                .tint(.white)
                .padding(.horizontal, 14)
                .frame(height: 48)

            Button(action: submitSearch) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 17, weight: .bold))
                    .frame(width: 44, height: 44)
                    .background(Color.braveAccent)
                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .foregroundStyle(.white)
            }
            .accessibilityLabel("Search Brave")
        }
        .padding(6)
        .background(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .fill(Color.braveSurface)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(Color.white.opacity(0.12), lineWidth: 1)
        )
        .padding(.top, 6)
    }

    private func tileButton(_ tile: HomeTile) -> some View {
        Button {
            searchFocused = false
            onOpen(tile.url)
        } label: {
            HStack(spacing: 10) {
                Image(systemName: tile.symbol)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(Color.braveAccent)
                    .frame(width: 36, height: 36)
                    .background(Color.white.opacity(0.06))
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))

                VStack(alignment: .leading, spacing: 2) {
                    Text(tile.name)
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(.white)
                        .lineLimit(1)
                    Text(tile.host)
                        .font(.system(size: 11))
                        .foregroundStyle(Color.white.opacity(0.5))
                        .lineLimit(1)
                }

                Spacer(minLength: 0)
            }
            .padding(12)
            .frame(maxWidth: .infinity, minHeight: 64, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(Color.braveSurface)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .stroke(Color.white.opacity(0.08), lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(tile.name), \(tile.host)")
    }

    private func submitSearch() {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        searchFocused = false
        onSearch(trimmed)
    }
}

private extension Color {
    static let braveAccent = Color(red: 251.0 / 255.0, green: 84.0 / 255.0, blue: 43.0 / 255.0)
    static let braveSurface = Color(red: 17.0 / 255.0, green: 17.0 / 255.0, blue: 17.0 / 255.0)
}
