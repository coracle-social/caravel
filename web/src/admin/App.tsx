import { Router, Route } from "@solidjs/router"
import { ADMIN_BASE } from "@/shared/lib/config"
import RelayEdit from "@/shared/views/RelayEdit"
import Layout from "@/admin/components/Layout"
import Activity from "@/admin/pages/Activity"
import InvoiceDetail from "@/admin/pages/invoices/Detail"
import InvoiceList from "@/admin/pages/invoices/List"
import Moderation from "@/admin/pages/Moderation"
import Overview from "@/admin/pages/Overview"
import RelayDetail from "@/admin/pages/relays/Detail"
import RelayList from "@/admin/pages/relays/List"
import TenantDetail from "@/admin/pages/tenants/Detail"
import TenantList from "@/admin/pages/tenants/List"

export default function App() {
  return (
    <Router root={Layout} base={ADMIN_BASE}>
      <Route path="/" component={Overview} />
      <Route path="/tenants" component={TenantList} />
      <Route path="/tenants/:id" component={TenantDetail} />
      <Route path="/relays" component={RelayList} />
      <Route path="/relays/:id" component={RelayDetail} />
      <Route path="/relays/:id/edit" component={() => <RelayEdit basePath="/relays" title="Edit Relay (Admin)" />} />
      <Route path="/invoices" component={InvoiceList} />
      <Route path="/invoices/:id" component={InvoiceDetail} />
      <Route path="/moderation" component={Moderation} />
      <Route path="/activity" component={Activity} />
    </Router>
  )
}
