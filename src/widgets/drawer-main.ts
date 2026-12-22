import { mount } from 'svelte';
import '../styles/base.css';
import './widgets.css';
import Drawer from './Drawer.svelte';

mount(Drawer, { target: document.getElementById('app')! });
