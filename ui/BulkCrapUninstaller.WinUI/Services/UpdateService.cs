using System.Net.Http;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace BulkCrapUninstaller.WinUI.Services;

public sealed class GitHubReleaseAsset
{
    [JsonPropertyName("name")] public string Name { get; set; } = string.Empty;
    [JsonPropertyName("browser_download_url")] public string BrowserDownloadUrl { get; set; } = string.Empty;
    [JsonPropertyName("size")] public long Size { get; set; }
}

public sealed class GitHubReleaseInfo
{
    [JsonPropertyName("tag_name")] public string TagName { get; set; } = string.Empty;
    [JsonPropertyName("name")] public string Name { get; set; } = string.Empty;
    [JsonPropertyName("body")] public string Body { get; set; } = string.Empty;
    [JsonPropertyName("html_url")] public string HtmlUrl { get; set; } = string.Empty;
    [JsonPropertyName("published_at")] public DateTimeOffset? PublishedAt { get; set; }
    [JsonPropertyName("assets")] public List<GitHubReleaseAsset> Assets { get; set; } = new();
}

public sealed class UpdateCheckResult
{
    public string CurrentVersion { get; set; } = string.Empty;
    public string LatestVersion { get; set; } = string.Empty;
    public bool IsUpdateAvailable { get; set; }
    public GitHubReleaseInfo Release { get; set; } = new();
    public GitHubReleaseAsset? InstallerAsset { get; set; }
    public GitHubReleaseAsset? PortableAsset { get; set; }
}

/// <summary>
/// Fetches the latest GitHub Release for Bulk Crap Uninstaller and downloads the Setup EXE updater.
/// </summary>
public static class UpdateService
{
    public const string RepoOwner = "henrylokcw";
    public const string RepoName = "Bulk-Crap-Uninstaller";
    public const string ReleasesPageUrl = $"https://github.com/{RepoOwner}/{RepoName}/releases";
    private const string LatestReleaseApiUrl = $"https://api.github.com/repos/{RepoOwner}/{RepoName}/releases/latest";

    private static readonly HttpClient Http = CreateClient();

    private static HttpClient CreateClient()
    {
        var client = new HttpClient { Timeout = TimeSpan.FromSeconds(30) };
        client.DefaultRequestHeaders.UserAgent.ParseAdd("BulkCrapUninstaller-WinUI/1.0");
        client.DefaultRequestHeaders.Accept.ParseAdd("application/vnd.github+json");
        return client;
    }

    public static async Task<UpdateCheckResult> CheckForUpdatesAsync(string currentVersion)
    {
        using var resp = await Http.GetAsync(LatestReleaseApiUrl);
        if (!resp.IsSuccessStatusCode)
        {
            throw new InvalidOperationException($"GitHub Releases API returned HTTP {(int)resp.StatusCode} ({resp.ReasonPhrase}).");
        }

        var json = await resp.Content.ReadAsStringAsync();
        var release = JsonSerializer.Deserialize<GitHubReleaseInfo>(json)
                      ?? throw new InvalidOperationException("Failed to parse GitHub Release metadata.");

        var latestClean = release.TagName.Trim().TrimStart('v', 'V');
        var currentClean = currentVersion.Trim().TrimStart('v', 'V');

        bool isNewer = IsVersionNewer(currentClean, latestClean);

        var installer = release.Assets.FirstOrDefault(a =>
            a.Name.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) &&
            a.Name.Contains("Setup", StringComparison.OrdinalIgnoreCase));

        var portable = release.Assets.FirstOrDefault(a =>
            a.Name.EndsWith(".zip", StringComparison.OrdinalIgnoreCase));

        return new UpdateCheckResult
        {
            CurrentVersion = currentClean,
            LatestVersion = latestClean,
            IsUpdateAvailable = isNewer,
            Release = release,
            InstallerAsset = installer,
            PortableAsset = portable
        };
    }

    public static async Task<string> DownloadAssetAsync(
        GitHubReleaseAsset asset,
        IProgress<double>? progress = null,
        CancellationToken ct = default)
    {
        var tempDir = Path.Combine(Path.GetTempPath(), "BulkCrapUninstaller-Updates");
        Directory.CreateDirectory(tempDir);
        var destPath = Path.Combine(tempDir, asset.Name);

        using var downloadClient = new HttpClient { Timeout = TimeSpan.FromMinutes(10) };
        downloadClient.DefaultRequestHeaders.UserAgent.ParseAdd("BulkCrapUninstaller-WinUI/1.0");

        using var resp = await downloadClient.GetAsync(asset.BrowserDownloadUrl, HttpCompletionOption.ResponseHeadersRead, ct);
        resp.EnsureSuccessStatusCode();

        var totalBytes = resp.Content.Headers.ContentLength ?? asset.Size;
        await using var src = await resp.Content.ReadAsStreamAsync(ct);
        await using var dst = new FileStream(destPath, FileMode.Create, FileAccess.Write, FileShare.None, 81920, true);

        var buffer = new byte[81920];
        long readTotal = 0;
        int read;
        while ((read = await src.ReadAsync(buffer, ct)) > 0)
        {
            await dst.WriteAsync(buffer.AsMemory(0, read), ct);
            readTotal += read;
            if (totalBytes > 0)
            {
                progress?.Report(Math.Clamp(readTotal * 100.0 / totalBytes, 0, 100));
            }
        }

        progress?.Report(100);
        return destPath;
    }

    private static bool IsVersionNewer(string current, string latest)
    {
        if (Version.TryParse(NormalizeToVersion(current), out var curVer)
            && Version.TryParse(NormalizeToVersion(latest), out var latVer))
        {
            return latVer > curVer;
        }
        return !string.Equals(current, latest, StringComparison.OrdinalIgnoreCase) && !string.IsNullOrWhiteSpace(latest);
    }

    private static string NormalizeToVersion(string raw)
    {
        var clean = raw.Split('-')[0].Trim();
        var parts = clean.Split('.');
        return parts.Length switch
        {
            1 => $"{clean}.0",
            _ => clean
        };
    }
}
