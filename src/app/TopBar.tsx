import { useLayout } from '../core/layout'
import { Search } from '../core/ui/icons'
import { ThemeMenu } from '../core/ui/ThemeMenu'
import { useSearch } from '../features/search/store'

/** The strip along the top of every page: the sidebar buttons when it is hidden, and the theme menu at the right. */
export function TopBar() {
  const { sidebarOpen, toggleSidebar } = useLayout()
  const showSearch = useSearch((s) => s.show)
  return (
    <div className="topbar">
      <span className="topbar-left">
        {!sidebarOpen && (
          <>
            <button className="btn ghost icon" aria-label="Show sidebar" title="Show sidebar (Ctrl+B)" onClick={toggleSidebar}>»</button>
            <button className="btn ghost icon" aria-label="Search" title="Search everything (Ctrl+K)" onClick={() => showSearch()}><Search /></button>
          </>
        )}
      </span>
      <ThemeMenu />
    </div>
  )
}
